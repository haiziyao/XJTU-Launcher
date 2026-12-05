//! Data exchanged with Launcher-owned storage.

use crate::AccessMode;
use serde::{Deserialize, Serialize};
use zeroize::Zeroize;

#[derive(Clone, Deserialize, Serialize)]
#[serde(transparent)]
pub struct SavedPassword(pub String);
impl Drop for SavedPassword {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

/// A service that keeps its own login: cookie jar plus, for the profile
/// system, a bearer token read from the OAuth landing URL.
#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SiteSession {
    #[serde(default)]
    pub cookies: Option<String>,
    #[serde(default)]
    pub token: Option<String>,
    #[serde(default)]
    pub system_type: Option<String>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Account {
    pub id: String,
    pub username: String,
    pub degree: String,
    pub name: Option<String>,
    pub student_id: Option<String>,
    pub avatar: Option<String>,
    pub mode: AccessMode,
    pub token: String,
    pub cookies: String,
    /// Separate CAS session for services that refuse WebVPN (card, fitness, profile).
    #[serde(default)]
    pub direct_cookies: Option<String>,
    /// WebVPN portal session, registered alongside the direct one so callers
    /// (the community API) can use the VPN when a campus route is unreachable
    /// even though the account normally uses direct access.
    #[serde(default)]
    pub webvpn_cookies: Option<String>,
    /// Per-service sessions keyed by feature id (for example `profile`).
    #[serde(default)]
    pub sites: std::collections::HashMap<String, SiteSession>,
    #[serde(default)]
    pub password: Option<SavedPassword>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub id: String,
    pub username: String,
    pub degree: String,
    pub name: Option<String>,
    pub student_id: Option<String>,
    pub avatar: Option<String>,
    pub access_mode: AccessMode,
    pub password_saved: bool,
}
impl From<&Account> for Profile {
    fn from(a: &Account) -> Self {
        Self {
            id: a.id.clone(),
            username: a.username.clone(),
            degree: a.degree.clone(),
            name: a.name.clone(),
            student_id: a.student_id.clone(),
            avatar: a.avatar.clone(),
            access_mode: a.mode,
            password_saved: a.password.is_some(),
        }
    }
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub degree: String,
    pub token: String,
    #[serde(default)]
    pub mode: AccessMode,
    #[serde(default)]
    pub cookies: Option<String>,
}

impl From<&Account> for Session {
    fn from(account: &Account) -> Self {
        Self {
            degree: account.degree.clone(),
            token: account.token.clone(),
            mode: account.mode,
            cookies: Some(account.cookies.clone()),
        }
    }
}
