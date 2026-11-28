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
    pub(crate) async fn mutate_book<F, T>(&self, f: F) -> Result<T, String>
    where
        F: FnOnce(&mut Book) -> Result<T, String>,
    {
        self.ensure_available()?;
        let mut guard = self.book.write().await;
        let mut next = (*guard).clone();
        let value = f(&mut next)?;
        accounts::save(&self.path, &next)?;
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
        let profile = self.mutate_book(|book| book.upsert(account)).await?;
        self.generation.fetch_add(1, Ordering::SeqCst);
        Ok(profile)
    }

    pub(crate) async fn switch(&self, account_id: &str) -> Result<(), String> {
        self.mutate_book(|book| book.select(account_id)).await?;
        self.generation.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }

    /// Returns whether the removed account was the active one.
    pub(crate) async fn remove(&self, account_id: &str) -> Result<bool, String> {
        let was_active = self
            .mutate_book(|book| {
                let was_active = book.active_id.as_deref().is_some_and(|id| id == account_id);
                book.remove(account_id)?;
                Ok(was_active)
            })
            .await?;
        if was_active {
            self.generation.fetch_add(1, Ordering::SeqCst);
        }
        Ok(was_active)
    }

    pub(crate) async fn forget_password(&self, account_id: &str) -> Result<(), String> {
        self.mutate_book(|book| book.forget_password(account_id))
            .await
    }

    pub(crate) async fn logout(&self) -> Result<(), String> {
        self.mutate_book(|book| {
            if let Some(id) = book.active_id.clone() {
                book.remove(&id)?;
            }
            Ok(())
        })
        .await?;
        self.generation.fetch_add(1, Ordering::SeqCst);
        Ok(())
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
