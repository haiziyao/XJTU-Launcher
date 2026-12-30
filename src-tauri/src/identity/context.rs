//! One in-process login context shared by every campus feature.
//!
//! `auth.json` stays the durable store, but the app no longer re-reads it for
//! every request. [`LoginContext`] keeps the account book behind one lock, lets
//! readers take a stable snapshot, and funnels every refresh through
//! [`LoginContext::patch_account`] so concurrent pages cannot overwrite each
//! other with stale sessions.
//!
//! Network logins never run while the write lock is held. Each service instead
//! takes a per-service flight (see [`LoginContext::flight`]); the first caller
//! logs in, later callers see the bumped revision and skip the duplicate login.

pub(crate) use super::core_session::CoreSession;
use crate::identity::accounts::{self, Account, Book, Profile, SiteSession};
use crate::network::AccessMode;
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex,
    },
};
use tokio::sync::{OwnedMutexGuard, RwLock, RwLockWriteGuard};
use zeroize::Zeroizing;

/// A stable copy of the active account plus the generation it belongs to.
#[derive(Clone)]
pub(crate) struct Snapshot {
    pub(crate) account: Account,
    pub(crate) generation: u64,
}

impl Account {
    // Called only on the account frozen by LoginContext::snapshot.
    pub(crate) fn library_cookies(&self) -> Option<&str> {
        self.sites
            .get("library")?
            .cookies
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
    }
}

impl Snapshot {
    pub(crate) fn lms_cookies(&self) -> Option<&str> {
        self.account
            .sites
            .get("lms")?
            .cookies
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty())
    }
}

/// Everything a service needs to sign in again with the saved password.
pub(crate) struct Credentials {
    pub(crate) account_id: String,
    pub(crate) generation: u64,
    pub(crate) username: String,
    pub(crate) degree: String,
    pub(crate) password: Option<Zeroizing<String>>,
    pub(crate) mode: AccessMode,
    pub(crate) cookies: String,
    pub(crate) direct_cookies: Option<String>,
}

/// The single campus-login runtime.
pub(crate) struct LoginContext {
    path: PathBuf,
    book: RwLock<Book>,
    /// Mirror of `book.active_id` for synchronous callers such as cache scope.
    active_id: std::sync::RwLock<Option<String>>,
    /// Kept when the initial load fails so the UI can explain why auth is
    /// unavailable instead of silently showing "not logged in".
    load_error: Mutex<Option<String>>,
    generation: AtomicU64,
    core: Mutex<Option<CoreSession>>,
    /// Bumped whenever a service session is replaced; auto-renewal uses it to
    /// skip a second login that a queued request no longer needs.
    revisions: Mutex<HashMap<String, u64>>,
    flights: Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
}

impl LoginContext {
    /// Loads the durable book once at startup. A corrupt file is reported on
    /// the first read instead of preventing the app from starting.
    pub(crate) fn bootstrap(path: PathBuf) -> Self {
        let (book, error) = match accounts::load(&path) {
            Ok(book) => (book, None),
            Err(error) => (Book::default(), Some(error)),
        };
        let active_id = book.active_id.clone();
        Self {
            path,
            book: RwLock::new(book),
            active_id: std::sync::RwLock::new(active_id),
            load_error: Mutex::new(error),
            generation: AtomicU64::new(0),
            core: Mutex::new(None),
            revisions: Mutex::new(HashMap::new()),
            flights: Mutex::new(HashMap::new()),
        }
    }

    /// Synchronous active-account id for cache paths that cannot await.
    pub(crate) fn active_id(&self) -> Option<String> {
        self.active_id.read().ok().and_then(|id| id.clone())
    }

    fn sync_active_id(&self, book: &Book) {
        if let Ok(mut id) = self.active_id.write() {
            *id = book.active_id.clone();
        }
    }

    /// Starts without a usable store (for example the data folder could not be
    /// resolved). Reads report the stored error and writes refuse to run, so a
    /// broken path never overwrites auth.json.
    pub(crate) fn unavailable(error: String) -> Self {
        Self {
            path: PathBuf::new(),
            book: RwLock::new(Book::default()),
            active_id: std::sync::RwLock::new(None),
            load_error: Mutex::new(Some(error)),
            generation: AtomicU64::new(0),
            core: Mutex::new(None),
            revisions: Mutex::new(HashMap::new()),
            flights: Mutex::new(HashMap::new()),
        }
    }

    fn ensure_available(&self) -> Result<(), String> {
        if self.path.as_os_str().is_empty() {
            return Err(self
                .load_error()
                .unwrap_or_else(|| "本地凭据存储不可用".into()));
        }
        Ok(())
    }

    /// Tries to fence account operations without waiting; the updater uses it
    /// so installing cannot race a login or account switch.
    pub(crate) fn try_write(&self) -> Result<RwLockWriteGuard<'_, Book>, String> {
        self.book
            .try_write()
            .map_err(|_| "账号操作正在执行".to_string())
    }

    pub(crate) fn generation(&self) -> u64 {
        self.generation.load(Ordering::SeqCst)
    }

    pub(crate) fn revision(&self, service: &str) -> u64 {
        self.revisions
            .lock()
            .ok()
            .and_then(|map| map.get(service).copied())
            .unwrap_or(0)
    }

    /// Marks a service session as refreshed. Auto-renewal callers use this
    /// through `LoginContext::revision` to skip duplicate logins.
    pub(crate) fn note_refresh(&self, service: &str) {
        self.bump_revision(service);
    }

    fn bump_revision(&self, service: &str) {
        if let Ok(mut map) = self.revisions.lock() {
            *map.entry(service.to_string()).or_insert(0) += 1;
        }
    }

    fn note_error(&self) {
        if let Ok(mut error) = self.load_error.lock() {
            *error = None;
        }
    }

    fn load_error(&self) -> Option<String> {
        self.load_error.lock().ok().and_then(|error| error.clone())
    }

    pub(crate) async fn snapshot(&self) -> Result<Snapshot, String> {
        let book = self.book.read().await;
        let Some(account) = book.active() else {
            return Err(self
                .load_error()
                .unwrap_or_else(|| "请先登录校园账号".into()));
        };
        Ok(Snapshot {
            account: account.clone(),
            generation: self.generation.load(Ordering::SeqCst),
        })
    }

    fn current<'a>(&self, book: &'a Book, snapshot: &Snapshot) -> Result<&'a Account, String> {
        book.active()
            .filter(|account| {
                account.id == snapshot.account.id && self.generation() == snapshot.generation
            })
            .ok_or_else(|| "账号已切换，请重新打开".to_string())
    }

    pub(crate) async fn ensure_current(&self, snapshot: &Snapshot) -> Result<(), String> {
        let book = self.book.read().await;
        self.current(&book, snapshot).map(|_| ())
    }

    pub(crate) async fn core_session(
        &self,
        snapshot: &Snapshot,
    ) -> Result<Option<CoreSession>, String> {
        // Read credentials from the live book, never from a retained snapshot.
        let cached = || self.core.lock().unwrap_or_else(|e| e.into_inner()).clone();
        {
            let book = self.book.read().await;
            let account = self.current(&book, snapshot)?;
            if account.password.is_none() {
                return Ok(None);
            }
            if let Some(session) = cached() {
                return Ok(Some(session));
            }
        }
        let _flight = self.flight("login-core").await;
        let account = {
            let book = self.book.read().await;
            let account = self.current(&book, snapshot)?;
            if let Some(session) = cached() {
                return Ok(Some(session));
            }
            account.clone()
        };
        // Device name resolution may invoke scutil on macOS.
        let session = tokio::task::spawn_blocking(move || CoreSession::new(&account))
            .await
            .map_err(|_| "校园登录上下文初始化失败")??;
        let book = self.book.read().await;
        self.current(&book, snapshot)?;
        *self.core.lock().unwrap_or_else(|e| e.into_inner()) = session.clone();
        Ok(session)
    }

    // Called under the book write lock after a successful durable write.
    fn invalidate_session(&self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
        if let Some(session) = self.core.lock().unwrap_or_else(|e| e.into_inner()).take() {
            session.ctx.forget_password();
        }
    }

    pub(crate) async fn account(&self, id: &str) -> Option<Account> {
        self.book
            .read()
            .await
            .accounts
            .iter()
            .find(|account| account.id == id)
            .cloned()
    }

    pub(crate) async fn view(&self) -> accounts::AccountList {
        self.book.read().await.view()
    }

    pub(crate) async fn credentials(&self) -> Result<Credentials, String> {
        let snapshot = self.snapshot().await?;
        let account = snapshot.account;
        Ok(Credentials {
            account_id: account.id,
            generation: snapshot.generation,
            username: account.username,
            degree: account.degree,
            password: account
                .password
                .as_ref()
                .map(|saved| Zeroizing::new(saved.0.clone())),
            mode: account.mode,
            cookies: account.cookies,
            direct_cookies: account.direct_cookies,
        })
    }

    /// Mutates the whole book atomically: the new value is only visible (and
    /// only replaces the file) after it passed validation and the save.
    async fn mutate_book<F, T>(&self, expected_generation: Option<u64>, f: F) -> Result<T, String>
    where
        F: FnOnce(&mut Book) -> Result<(T, bool), String>,
    {
        self.ensure_available()?;
        let mut guard = self.book.write().await;
        if expected_generation.is_some_and(|expected| expected != self.generation()) {
            return Err("账号已切换，请重新打开".into());
        }
        let mut next = (*guard).clone();
        let (value, invalidate) = f(&mut next)?;
        accounts::save(&self.path, &next)?;
        if invalidate {
            self.invalidate_session();
        }
        self.sync_active_id(&next);
        *guard = next;
        self.note_error();
        Ok(value)
    }

    pub(crate) async fn patch_account<F, T>(
        &self,
        account_id: &str,
        expected_generation: Option<u64>,
        f: F,
    ) -> Result<T, String>
    where
        F: FnOnce(&mut Account) -> Result<T, String>,
    {
        self.ensure_available()?;
        let mut guard = self.book.write().await;
        if expected_generation.is_some_and(|generation| generation != self.generation()) {
            return Err("账号已切换，请重新打开".into());
        }
        let mut next = (*guard).clone();
        let account = next
            .accounts
            .iter_mut()
            .find(|account| account.id == account_id)
            .ok_or("校园账号不存在")?;
        let value = f(account)?;
        accounts::save(&self.path, &next)?;
        self.sync_active_id(&next);
        *guard = next;
        self.note_error();
        Ok(value)
    }

    /// Replaces one service session and bumps its revision. `portal` is for the
    /// WebVPN jar refresh that LMS/library logins can produce.
    pub(crate) async fn set_site(
        &self,
        account_id: &str,
        expected_generation: u64,
        service: &str,
        site: SiteSession,
        portal: Option<String>,
    ) -> Result<(), String> {
        self.patch_account(account_id, Some(expected_generation), |account| {
            if let Some(cookies) = portal {
                account.cookies = cookies;
            }
            account.sites.insert(service.to_string(), site);
            Ok(())
        })
        .await?;
        self.bump_revision(service);
        Ok(())
    }

    /// Adds or updates an account after an interactive login and invalidates
    /// every in-flight request from the previous active account.
    pub(crate) async fn upsert(&self, account: Account) -> Result<Profile, String> {
        self.mutate_book(None, |book| Ok((book.upsert(account)?, true)))
            .await
    }

    pub(crate) async fn renew_account(
        &self,
        generation: u64,
        mut account: Account,
    ) -> Result<(), String> {
        self.mutate_book(Some(generation), |book| {
            let active = book.active().ok_or("账号已切换，请重新打开")?;
            if active.username != account.username
                || active.degree != account.degree
                || matches!((&active.student_id, &account.student_id), (Some(a),Some(b)) if a != b)
            {
                return Err("校园账号身份不一致，已拒绝续期".into());
            }
            // Merge under the write lock. A parallel service refresh may have
            // updated its cookies while CAS was pending.
            account.sites = active.sites.clone();
            account.direct_cookies = account
                .direct_cookies
                .or_else(|| active.direct_cookies.clone());
            account.webvpn_cookies = account
                .webvpn_cookies
                .or_else(|| active.webvpn_cookies.clone());
            account.password = active.password.clone();
            account.student_id = account.student_id.or_else(|| active.student_id.clone());
            book.upsert(account)?;
            Ok(((), true))
        })
        .await
    }

    pub(crate) async fn switch(&self, account_id: &str) -> Result<(), String> {
        self.mutate_book(None, |book| {
            book.select(account_id)?;
            Ok(((), true))
        })
        .await
    }

    pub(crate) async fn remove(&self, account_id: &str) -> Result<bool, String> {
        self.mutate_book(None, |book| {
            let active = book.active_id.as_deref() == Some(account_id);
            book.remove(account_id)?;
            Ok((active, active))
        })
        .await
    }

    pub(crate) async fn forget_password(&self, account_id: &str) -> Result<(), String> {
        self.mutate_book(None, |book| {
            book.forget_password(account_id)?;
            Ok(((), book.active_id.as_deref() == Some(account_id)))
        })
        .await
    }

    pub(crate) async fn logout(&self) -> Result<(), String> {
        self.mutate_book(None, |book| {
            if let Some(id) = book.active_id.clone() {
                book.remove(&id)?;
            }
            Ok(((), true))
        })
        .await
    }

    /// Serializes sign-ins for one service. The returned guard must be held
    /// across the network login, never across the context write lock.
    pub(crate) async fn flight(&self, service: &'static str) -> OwnedMutexGuard<()> {
        let lock = match self.flights.lock() {
            Ok(mut map) => map
                .entry(service.to_string())
                .or_insert_with(|| Arc::new(tokio::sync::Mutex::new(())))
                .clone(),
            // A poisoned map only loses the single-flight optimization.
            Err(_) => Arc::new(tokio::sync::Mutex::new(())),
        };
        lock.lock_owned().await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accounts::SavedPassword;

    // Keep tests independent of the OS credential vault.
    async fn signed_in(username: &str) -> LoginContext {
        let login = LoginContext::unavailable("unused".into());
        let mut book = login.book.write().await;
        book.upsert(Account {
            id: uuid::Uuid::new_v4().to_string(),
            username: username.into(),
            degree: "undergraduate".into(),
            name: None,
            student_id: None,
            avatar: None,
            mode: AccessMode::Direct,
            token: "test".into(),
            cookies: "[]".into(),
            direct_cookies: None,
            webvpn_cookies: None,
            sites: Default::default(),
            password: Some(SavedPassword("test".into())),
        })
        .unwrap();
        drop(book);
        login
    }

    #[tokio::test]
    async fn core_requester_respects_policy_before_network_io() {
        use xjtu_login_core::{AccessMode as Mode, AccessPolicy};
        let login = signed_in("alias").await;
        let snapshot = login.snapshot().await.unwrap();
        let mut session = login.core_session(&snapshot).await.unwrap().unwrap();
        assert!(matches!(session.policy, AccessPolicy::Auto));
        for (policy, expected) in [
            (AccessPolicy::Direct, Mode::Direct),
            (AccessPolicy::WebVpn, Mode::WebVpn),
            (AccessPolicy::Auto, Mode::Direct),
        ] {
            session.policy = policy;
            let hint = session
                .requester()
                .mode_for(crate::school::JWXT_ENTRY)
                .await;
            assert_eq!(hint.unwrap(), expected);
        }
    }

    #[tokio::test]
    #[ignore = "reads public notices over the network with a synthetic account"]
    async fn core_public_notices_require_no_login() {
        use xjtu_login_core::service::{Channel, PublicServices};
        let login = signed_in("alias").await;
        let snapshot = login.snapshot().await.unwrap();
        let session = login.core_session(&snapshot).await.unwrap().unwrap();
        let public = PublicServices::new();
        let services = session.services();
        for notices in [public.notices(), services.notices()] {
            let rows = notices.latest(Channel::Dean).await.unwrap();
            assert!(!rows.is_empty());
        }
    }

    #[tokio::test]
    #[ignore = "anonymous network check against the undergraduate portal"]
    async fn core_anonymous_routes() {
        use xjtu_login_core::{AccessMode as Mode, AccessPolicy};
        let login = signed_in("alias").await;
        let snapshot = login.snapshot().await.unwrap();
        let mut session = login.core_session(&snapshot).await.unwrap().unwrap();
        let mut failures = 0;
        for policy in [
            AccessPolicy::Direct,
            AccessPolicy::WebVpn,
            AccessPolicy::Auto,
        ] {
            session.ctx.clear_route_preferences();
            session.policy = policy;
            let start = std::time::Instant::now();
            let result = session
                .requester()
                .auto_login(false)
                .get(crate::school::JWXT_ENTRY)
                .send()
                .await;
            let elapsed = start.elapsed();
            let Ok(response) = result else {
                eprintln!("{policy:?}: no response, {elapsed:?}");
                failures += 1;
                continue;
            };
            let mode = response.extensions().get::<Mode>().copied();
            let status = response.status();
            eprintln!("{policy:?}: {mode:?}, {status}, {elapsed:?}");
            if !matches!(
                (policy, mode),
                (AccessPolicy::Direct, Some(Mode::Direct))
                    | (AccessPolicy::WebVpn, Some(Mode::WebVpn))
                    | (AccessPolicy::Auto, Some(_))
            ) || !(status.is_success() || status.is_redirection())
            {
                failures += 1;
            }
        }
        assert_eq!(failures, 0);
    }

    #[tokio::test]
    async fn concurrent_reads_share_identity_but_reauthentication_starts_fresh() {
        let login = signed_in("alias").await;
        let old = login.snapshot().await.unwrap();
        let (a, b) = tokio::join!(login.core_session(&old), login.core_session(&old));
        let a = a.unwrap().unwrap();
        let b = b.unwrap().unwrap();
        a.ctx.check_student_number("001").unwrap();
        assert!(b.ctx.check_student_number("002").is_err());
        login.invalidate_session();
        assert!(login.ensure_current(&old).await.is_err());
        assert!(login.core_session(&old).await.is_err());
        let new = login.snapshot().await.unwrap();
        let c = login.core_session(&new).await.unwrap().unwrap();
        assert_eq!(a.ctx.visitor_id(), c.ctx.visitor_id());
        c.ctx.check_student_number("002").unwrap();
    }

    #[tokio::test]
    async fn snapshot_cannot_restore_a_forgotten_password_or_override_student_id() {
        let login = signed_in("001").await;
        let old = login.snapshot().await.unwrap();
        login.book.write().await.accounts[0].student_id = Some("002".into());
        assert!(login.core_session(&old).await.is_err());
        login
            .book
            .write()
            .await
            .forget_password(&old.account.id)
            .unwrap();
        assert!(login.core_session(&old).await.unwrap().is_none());
    }
}
