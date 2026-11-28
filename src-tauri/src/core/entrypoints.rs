//! Cloud-published ApiHub entry points.
//!
//! A small read-only JSON file tells the client where the campus-local ApiHub
//! lives and which WebVPN prefix reaches it off campus. The file itself is
//! fetched without credentials; the campus address is safe to take from it
//! because TLS is still validated against the configured host name.
//!
//! The result is cached under `~/.xjtu-launcher/state/entrypoints.json` for
//! half an hour. The campus address comes from DHCP, so a long cache would keep
//! pointing at a stale host after the device moves. A missing or broken cache is
//! a normal miss: the caller simply falls back to the public endpoint.

use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::Path,
    time::{Duration, SystemTime},
};

/// The only URL this module ever reads from the cloud.
const SOURCE: &str = "https://api.xjtu-launcher.cn/entrypoints.json";
/// Refreshing must never hold up a page longer than this.
const REFRESH_TIMEOUT: Duration = Duration::from_secs(3);
/// A cached copy is reused for half an hour before another refresh is
/// attempted. The campus address is DHCP-assigned, so a longer window would
/// hide a moved device for too long.
const MAX_AGE: Duration = Duration::from_secs(30 * 60);
const MAX_BODY: usize = 64 * 1024;

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub struct Entrypoints {
    #[serde(default)]
    pub campus: Option<Campus>,
    #[serde(default)]
    pub webvpn: Option<Webvpn>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub struct Campus {
    #[serde(default)]
    pub host: String,
    #[serde(default)]
    pub port: u16,
    /// The address the host name resolves to on campus. Applied as a DNS
    /// override; the certificate is still checked against `host`.
    #[serde(default)]
    pub address: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub struct Webvpn {
    /// Full WebVPN mapping prefix, already ending in a slash.
    #[serde(default)]
    pub base: String,
}

/// Fresh cached entry points, or the last cached copy when a refresh fails.
/// `None` only when there is neither a cache nor a successful refresh, which
/// leaves the caller on the public endpoint.
pub(crate) async fn load(cache_path: &Path) -> Option<Entrypoints> {
    let cached = read_cached(cache_path);
    if let Some((entry, fresh)) = &cached {
        if *fresh {
            return Some(entry.clone());
        }
    }
    match refresh().await {
        Some(entry) => {
            if let Ok(bytes) = serde_json::to_vec(&entry) {
                write_atomic(cache_path, &bytes);
            }
            Some(entry)
        }
        None => cached.map(|(entry, _)| entry),
    }
}

fn read_cached(path: &Path) -> Option<(Entrypoints, bool)> {
    let bytes = fs::read(path).ok()?;
    let entry: Entrypoints = serde_json::from_slice(&bytes).ok()?;
    let modified = fs::metadata(path).ok()?.modified().ok()?;
    Some((entry, is_fresh(modified, SystemTime::now(), MAX_AGE)))
}

/// Strictly older than `max_age` is stale. A small future timestamp (clock
/// skew) is still fresh, but a wild one cannot pin the cache indefinitely.
fn is_fresh(modified: SystemTime, now: SystemTime, max_age: Duration) -> bool {
    match now.duration_since(modified) {
        Ok(age) => age <= max_age,
        Err(error) => error.duration() <= max_age,
    }
}

async fn refresh() -> Option<Entrypoints> {
    // Deliberately no cookies, bearer token or saved session: this request is
    // public and only reads the one configured URL.
    let client = reqwest::Client::builder()
        .timeout(REFRESH_TIMEOUT)
        .user_agent(crate::network::USER_AGENT)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .ok()?;
    let response = client.get(SOURCE).send().await.ok()?;
    if !response.status().is_success() {
        return None;
    }
    let bytes = crate::network::limited_bytes(response, MAX_BODY)
        .await
        .ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// Write beside the target and rename so a crash cannot leave half a file.
/// Any failure is harmless: the next run just treats the cache as missing.
fn write_atomic(path: &Path, bytes: &[u8]) {
    let Some(dir) = path.parent() else {
        return;
    };
    if fs::create_dir_all(dir).is_err() {
        return;
    }
    let temp = path.with_extension("json.tmp");
    if fs::write(&temp, bytes).is_ok() {
        let _ = fs::rename(&temp, path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_payload_parses() {
        let entry: Entrypoints = serde_json::from_str(
            r#"{
                "campus": {"host": "pi.xjtu-launcher.cn", "port": 8443, "address": "10.69.254.9"},
                "webvpn": {"base": "https://webvpn.xjtu.edu.cn/http-8080/777/"},
                "updated": "2026-11-28T16:11:06Z"
            }"#,
        )
        .unwrap();
        let campus = entry.campus.unwrap();
        assert_eq!(campus.host, "pi.xjtu-launcher.cn");
        assert_eq!(campus.port, 8443);
        assert_eq!(campus.address, "10.69.254.9");
        assert_eq!(
            entry.webvpn.unwrap().base,
            "https://webvpn.xjtu.edu.cn/http-8080/777/"
        );
    }

    #[test]
    fn missing_fields_are_tolerated() {
        let entry: Entrypoints = serde_json::from_str(r#"{"webvpn": {}}"#).unwrap();
        assert!(entry.campus.is_none());
        assert!(entry.webvpn.unwrap().base.is_empty());

        let entry: Entrypoints = serde_json::from_str(r#"{"campus": {"host": "pi"}}"#).unwrap();
        let campus = entry.campus.unwrap();
        assert_eq!(campus.host, "pi");
        assert_eq!(campus.port, 0);
        assert!(campus.address.is_empty());

        let entry: Entrypoints = serde_json::from_str("{}").unwrap();
        assert!(entry.campus.is_none());
        assert!(entry.webvpn.is_none());
    }

    #[test]
    fn broken_json_is_a_miss() {
        assert!(serde_json::from_str::<Entrypoints>("{not json").is_err());
        assert!(serde_json::from_str::<Entrypoints>("null").is_err());
    }

    #[test]
    fn cache_age_uses_a_strict_half_hour_limit() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(10 * 24 * 60 * 60);
        assert!(is_fresh(now, now, MAX_AGE));
        assert!(is_fresh(now - MAX_AGE, now, MAX_AGE));
        assert!(!is_fresh(
            now - MAX_AGE - Duration::from_secs(1),
            now,
            MAX_AGE
        ));
        // A future timestamp from clock skew is tolerated, but not forever.
        assert!(is_fresh(now + Duration::from_secs(1), now, MAX_AGE));
        assert!(!is_fresh(
            now + MAX_AGE + Duration::from_secs(1),
            now,
            MAX_AGE
        ));
    }

    #[test]
    fn cache_files_are_written_and_read_back() {
        let dir = std::env::temp_dir().join(format!(
            "xjtu-entrypoints-{}-{:?}",
            std::process::id(),
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or_default()
        ));
        let path = dir.join("state/entrypoints.json");
        let entry = Entrypoints {
            campus: Some(Campus {
                host: "pi.xjtu-launcher.cn".into(),
                port: 8443,
                address: "10.69.254.9".into(),
            }),
            webvpn: Some(Webvpn {
                base: "https://webvpn.xjtu.edu.cn/http-8080/x/".into(),
            }),
        };
        write_atomic(&path, &serde_json::to_vec(&entry).unwrap());
        let (restored, fresh) = read_cached(&path).unwrap();
        assert_eq!(restored, entry);
        assert!(fresh);
        assert!(!path.with_extension("json.tmp").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn unusable_cache_reads_as_a_miss() {
        let dir = std::env::temp_dir().join(format!(
            "xjtu-entrypoints-bad-{}-{:?}",
            std::process::id(),
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or_default()
        ));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("entrypoints.json");
        fs::write(&path, b"{not json").unwrap();
        assert!(read_cached(&path).is_none());
        assert!(read_cached(&dir.join("missing.json")).is_none());
        let _ = fs::remove_dir_all(&dir);
    }
}
