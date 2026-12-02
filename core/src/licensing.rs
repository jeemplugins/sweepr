// Copyright (c) 2026 Jassim T Mohammad (Jeem Plugins). All rights reserved.
// SPDX-License-Identifier: LicenseRef-Sweepr-SAL-1.0

//! Sweepr Pro licensing through Freemius license-key activation.
//!
//! The app talks to the Freemius endpoints that need no secret key:
//! - activate:   POST /v1/products/{product}/licenses/activate.json
//! - validate:   GET  /v1/products/{product}/installs/{install}/license.json
//! - deactivate: POST /v1/products/{product}/licenses/deactivate.json
//! - sync:       PUT  /v1/installs/{install}.json  (Bearer install_api_token)
//!
//! The Freemius *secret* key never ships in the app. Anything that needs it
//! (upgrade links, webhooks) belongs on a server.
//!
//! HTTP is behind the [`Http`] trait so the logic is testable offline; the
//! app shell supplies the real transport.

use crate::{CoreError, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

const DAY: u64 = 24 * 60 * 60;
/// Re-check the licence with Freemius at most this often.
pub const CHECK_INTERVAL: u64 = DAY;
/// Pro keeps working offline for this long after the last successful check.
pub const OFFLINE_GRACE: u64 = 30 * DAY;
pub const DEFAULT_API_BASE: &str = "https://api.freemius.com";

// ------------------------------------------------------------------ config

/// Public product settings. IDs aren't secret; they're baked in at build time
/// from SWEEPR_FREEMIUS_PRODUCT_ID / SWEEPR_FREEMIUS_PLAN_ID.
#[derive(Debug, Clone)]
pub struct Config {
    pub product_id: Option<u64>,
    pub plan_id: Option<u64>,
    pub api_base: String,
}

impl Config {
    pub fn from_build() -> Self {
        let parse = |v: Option<&str>| {
            v.and_then(|s| s.trim().parse::<u64>().ok())
                .filter(|n| *n > 0)
        };
        // Debug builds can point at a local mock server for testing; release
        // builds always use the real Freemius API.
        #[cfg(debug_assertions)]
        let api_base =
            std::env::var("SWEEPR_FREEMIUS_API_BASE").unwrap_or_else(|_| DEFAULT_API_BASE.into());
        #[cfg(not(debug_assertions))]
        let api_base = DEFAULT_API_BASE.to_string();
        Config {
            product_id: parse(option_env!("SWEEPR_FREEMIUS_PRODUCT_ID")),
            plan_id: parse(option_env!("SWEEPR_FREEMIUS_PLAN_ID")),
            api_base,
        }
    }

    pub fn configured(&self) -> bool {
        self.product_id.is_some()
    }

    fn product(&self) -> Result<u64> {
        self.product_id.ok_or_else(|| {
            CoreError::Unsupported("licensing isn't configured in this build".into())
        })
    }

    /// Renews or upgrades an existing licence, keeping the same key.
    /// Format from the Freemius App Integration guide.
    pub fn renewal_url(&self, a: &Activation) -> Option<String> {
        let product = self.product_id?;
        let plan = a.plan_id.or(self.plan_id)?;
        let mut url = format!(
            "https://checkout.freemius.com/product/{product}/plan/{plan}/?license_key={}",
            enc(&a.license_key)
        );
        if let Some(p) = a.pricing_id {
            url.push_str(&format!("&pricing_id={p}"));
        }
        Some(url)
    }

    /// Hosted Freemius checkout for Sweepr Pro.
    pub fn checkout_url(&self) -> Option<String> {
        let (p, plan) = (self.product_id?, self.plan_id?);
        Some(format!(
            "https://checkout.freemius.com/app/{p}/plan/{plan}/"
        ))
    }
}

// ------------------------------------------------------------------- types

/// What's saved on disk after a successful activation.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Activation {
    pub license_key: String,
    pub uid: String,
    pub install_id: u64,
    pub install_api_token: String,
    pub plan_id: Option<u64>,
    pub plan_name: Option<String>,
    #[serde(default)]
    pub pricing_id: Option<u64>,
    /// "YYYY-MM-DD HH:MM:SS" (UTC), or None for lifetime licences.
    pub expiration: Option<String>,
    pub cancelled: bool,
    /// Last time a check was attempted / succeeded (Unix seconds).
    pub last_checked: u64,
    pub last_ok: u64,
    /// App version last reported to Freemius.
    #[serde(default)]
    pub synced_version: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "state"
)]
pub enum LicenseStatus {
    /// This build has no Freemius product ID.
    NotConfigured,
    Free,
    Pro {
        plan: Option<String>,
        /// None = lifetime.
        expires: Option<String>,
        /// True when the last check with Freemius didn't get through.
        offline: bool,
        key_hint: String,
    },
    Expired {
        plan: Option<String>,
        expired: String,
        key_hint: String,
    },
    Cancelled {
        key_hint: String,
    },
    /// Pro, but offline for longer than the grace period.
    CheckRequired {
        key_hint: String,
    },
}

impl LicenseStatus {
    pub fn is_pro(&self) -> bool {
        matches!(self, LicenseStatus::Pro { .. })
    }
}

/// Show only the last 4 characters of a key.
pub fn key_hint(key: &str) -> String {
    let chars: Vec<char> = key.chars().collect();
    let tail: String = chars[chars.len().saturating_sub(4)..].iter().collect();
    format!("••••{tail}")
}

// -------------------------------------------------------------------- http

pub struct HttpResponse {
    pub status: u16,
    pub body: String,
}

pub trait Http {
    /// `bearer` adds `Authorization: Bearer …`. Errors mean "couldn't reach the server".
    fn send(
        &self,
        method: &str,
        url: &str,
        body: Option<&Value>,
        bearer: Option<&str>,
    ) -> std::io::Result<HttpResponse>;
}

fn enc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            o.push(b as char);
        } else {
            o.push_str(&format!("%{b:02X}"));
        }
    }
    o
}

/// Freemius errors look like {"error":{"message":"…","code":"…"}}.
fn api_error(status: u16, body: &str) -> CoreError {
    let v: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let msg = v
        .pointer("/error/message")
        .or_else(|| v.get("message"))
        .and_then(Value::as_str)
        .map(str::to_string)
        .unwrap_or_else(|| format!("The licence server returned an error (HTTP {status})"));
    let msg = format!("{}.", msg.trim().trim_end_matches('.'));
    let hint = match status {
        404 => " Check the key in your purchase email and try again.",
        429 => " Too many attempts. Wait a minute and try again.",
        500..=599 => " This is a problem on the licence server. Try again later.",
        _ => "",
    };
    CoreError::Service(format!("{msg}{hint}"))
}

fn offline_error(e: std::io::Error) -> CoreError {
    CoreError::Service(format!(
        "Couldn't reach the licence server ({e}). Check your internet connection and try again."
    ))
}

// ------------------------------------------------------------------- dates

/// Days since 1970-01-01 for a proleptic Gregorian date (Howard Hinnant's algorithm).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Parses Freemius' "Y-m-d H:i:s" (UTC) into Unix seconds.
pub fn parse_expiration(s: &str) -> Option<u64> {
    let (date, time) = s.trim().split_once(' ').unwrap_or((s.trim(), "00:00:00"));
    let d: Vec<i64> = date
        .split('-')
        .map(|x| x.parse().ok())
        .collect::<Option<_>>()?;
    let t: Vec<i64> = time
        .split(':')
        .map(|x| x.parse().ok())
        .collect::<Option<_>>()?;
    if d.len() != 3 || t.len() != 3 || !(1..=12).contains(&d[1]) || !(1..=31).contains(&d[2]) {
        return None;
    }
    let secs = days_from_civil(d[0], d[1], d[2]) * 86_400 + t[0] * 3600 + t[1] * 60 + t[2];
    u64::try_from(secs).ok()
}

// --------------------------------------------------------------- device id

/// A stable 32-character device id. Hashes the OS machine id where there is
/// one (so reinstalling doesn't use up another activation); otherwise a
/// random id saved next to the licence.
pub fn device_uid(store_dir: &Path) -> Result<String> {
    if let Some(id) = os_machine_id().filter(|s| !s.trim().is_empty()) {
        let h = blake3::hash(format!("sweepr-freemius:{}", id.trim()).as_bytes());
        return Ok(h.to_hex()[..32].to_string());
    }
    let f = store_dir.join("device-id");
    if let Ok(s) = std::fs::read_to_string(&f) {
        let s = s.trim();
        if s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Ok(s.to_string());
        }
    }
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).map_err(|e| CoreError::Invalid(e.to_string()))?;
    let id: String = b.iter().map(|x| format!("{x:02x}")).collect();
    std::fs::create_dir_all(store_dir).map_err(|e| CoreError::io(store_dir, e))?;
    std::fs::write(&f, &id).map_err(|e| CoreError::io(&f, e))?;
    Ok(id)
}

fn os_machine_id() -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        ["/etc/machine-id", "/var/lib/dbus/machine-id"]
            .iter()
            .find_map(|p| std::fs::read_to_string(p).ok())
    }
    #[cfg(windows)]
    {
        use winreg::RegKey;
        use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_64KEY};
        RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey_with_flags(
                r"SOFTWARE\Microsoft\Cryptography",
                KEY_READ | KEY_WOW64_64KEY,
            )
            .and_then(|k| k.get_value::<String, _>("MachineGuid"))
            .ok()
    }
    #[cfg(target_os = "macos")]
    {
        let out = std::process::Command::new("/usr/sbin/ioreg")
            .args(["-rd1", "-c", "IOPlatformExpertDevice"])
            .output()
            .ok()?;
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .find(|l| l.contains("IOPlatformUUID"))
            .and_then(|l| l.split('"').nth(3).map(str::to_string))
    }
    #[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
    {
        None
    }
}

// ------------------------------------------------------------------- store

fn store_file(dir: &Path) -> PathBuf {
    dir.join("license.json")
}

pub fn load(dir: &Path) -> Option<Activation> {
    serde_json::from_str(&std::fs::read_to_string(store_file(dir)).ok()?).ok()
}

/// Atomic write, readable only by the current user on Unix.
pub fn save(dir: &Path, a: &Activation) -> Result<()> {
    std::fs::create_dir_all(dir).map_err(|e| CoreError::io(dir, e))?;
    let tmp = dir.join("license.json.tmp");
    let data = serde_json::to_vec_pretty(a).map_err(|e| CoreError::Invalid(e.to_string()))?;
    {
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        use std::io::Write;
        let mut f = opts.open(&tmp).map_err(|e| CoreError::io(&tmp, e))?;
        f.write_all(&data).map_err(|e| CoreError::io(&tmp, e))?;
        f.sync_all().map_err(|e| CoreError::io(&tmp, e))?;
    }
    let dst = store_file(dir);
    std::fs::rename(&tmp, &dst).map_err(|e| CoreError::io(&dst, e))
}

pub fn clear(dir: &Path) -> Result<()> {
    match std::fs::remove_file(store_file(dir)) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(CoreError::io(store_file(dir), e)),
    }
}

// ------------------------------------------------------------------ status

pub fn status(cfg: &Config, act: Option<&Activation>, now: u64) -> LicenseStatus {
    if !cfg.configured() {
        return LicenseStatus::NotConfigured;
    }
    let Some(a) = act else {
        return LicenseStatus::Free;
    };
    let hint = key_hint(&a.license_key);
    if a.cancelled {
        return LicenseStatus::Cancelled { key_hint: hint };
    }
    if let Some(exp) = &a.expiration
        && parse_expiration(exp).is_some_and(|t| t <= now)
    {
        return LicenseStatus::Expired {
            plan: a.plan_name.clone(),
            expired: exp.clone(),
            key_hint: hint,
        };
    }
    if now.saturating_sub(a.last_ok) > OFFLINE_GRACE {
        return LicenseStatus::CheckRequired { key_hint: hint };
    }
    LicenseStatus::Pro {
        plan: a.plan_name.clone(),
        expires: a.expiration.clone(),
        offline: a.last_checked > a.last_ok,
        key_hint: hint,
    }
}

pub fn needs_check(act: &Activation, now: u64) -> bool {
    now.saturating_sub(act.last_checked) >= CHECK_INTERVAL
}

// ----------------------------------------------------------------- actions

/// Describes this device to Freemius (shown in the dashboard's installs list).
#[derive(Debug, Clone, Default)]
pub struct Device {
    pub title: String,
    pub platform_version: String,
}

pub struct Licensing<'a, H: Http> {
    pub cfg: &'a Config,
    pub http: &'a H,
    /// Folder for license.json and the fallback device id.
    pub dir: &'a Path,
    pub app_version: &'a str,
    pub device: Device,
}

impl<H: Http> Licensing<'_, H> {
    pub fn activate(&self, license_key: &str, now: u64) -> Result<Activation> {
        let product = self.cfg.product()?;
        let key = license_key.trim();
        if key.is_empty() || key.len() > 256 || key.chars().any(char::is_whitespace) {
            return Err(CoreError::Service("That doesn't look like a licence key. Copy it from your purchase email and try again.".into()));
        }
        let uid = device_uid(self.dir)?;
        let url = format!(
            "{}/v1/products/{product}/licenses/activate.json",
            self.cfg.api_base
        );
        let body = json!({ "uid": uid, "license_key": key, "title": self.device.title, "version": self.app_version });
        let r = self
            .http
            .send("POST", &url, Some(&body), None)
            .map_err(offline_error)?;
        if !(200..300).contains(&r.status) {
            return Err(api_error(r.status, &r.body));
        }
        let v: Value = serde_json::from_str(&r.body)
            .map_err(|e| CoreError::Invalid(format!("unexpected reply from Freemius: {e}")))?;
        let install_id = v
            .get("install_id")
            .and_then(as_u64)
            .ok_or_else(|| api_error(r.status, &r.body))?;
        let token = v
            .get("install_api_token")
            .and_then(Value::as_str)
            .ok_or_else(|| api_error(r.status, &r.body))?;
        let mut a = Activation {
            license_key: key.to_string(),
            uid,
            install_id,
            install_api_token: token.to_string(),
            plan_id: v.get("license_plan_id").and_then(as_u64),
            plan_name: v
                .get("license_plan_name")
                .and_then(Value::as_str)
                .map(str::to_string),
            pricing_id: v.get("license_pricing_id").and_then(as_u64),
            expiration: None,
            cancelled: false,
            last_checked: now,
            last_ok: now,
            synced_version: Some(self.sync_marker()),
        };
        // The activation reply doesn't include the expiry; fetch it now, but
        // don't fail activation if this second call doesn't get through.
        let _ = self.apply_validation(&mut a, now);
        save(self.dir, &a)?;
        Ok(a)
    }

    /// Re-checks the saved licence. Network failures keep Pro working within
    /// the offline grace period; a licence Freemius rejects is marked cancelled.
    pub fn refresh(&self, now: u64) -> Result<Option<Activation>> {
        let Some(mut a) = load(self.dir) else {
            return Ok(None);
        };
        a.last_checked = now;
        let res = self.apply_validation(&mut a, now);
        if res.is_ok() && a.synced_version.as_deref() != Some(self.sync_marker().as_str()) {
            self.sync_install(&mut a);
        }
        save(self.dir, &a)?;
        res.map(|_| Some(a))
    }

    fn apply_validation(&self, a: &mut Activation, now: u64) -> Result<()> {
        let product = self.cfg.product()?;
        let url = format!(
            "{}/v1/products/{product}/installs/{}/license.json?uid={}&license_key={}",
            self.cfg.api_base,
            a.install_id,
            enc(&a.uid),
            enc(&a.license_key)
        );
        let r = self
            .http
            .send("GET", &url, None, None)
            .map_err(offline_error)?;
        match r.status {
            200..=299 => {
                let v: Value =
                    serde_json::from_str(&r.body).map_err(|e| CoreError::Invalid(e.to_string()))?;
                a.expiration = v
                    .get("expiration")
                    .and_then(Value::as_str)
                    .map(str::to_string);
                a.cancelled = v
                    .get("is_cancelled")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                if let Some(p) = v.get("plan_id").and_then(as_u64) {
                    a.plan_id = Some(p);
                }
                a.last_ok = now;
                Ok(())
            }
            // Client errors mean the key is no longer active on this device.
            400..=499 if r.status != 429 => {
                a.cancelled = true;
                a.last_ok = now;
                Err(api_error(r.status, &r.body))
            }
            _ => Err(api_error(r.status, &r.body)),
        }
    }

    /// What was last reported; a change in either triggers a new sync.
    fn sync_marker(&self) -> String {
        format!("{}|{}", self.app_version, self.device.platform_version)
    }

    /// Updates the Install in Freemius (app version, device name, OS version).
    /// Best effort and at most once per change, per the Freemius rate-limit advice.
    fn sync_install(&self, a: &mut Activation) {
        let url = format!("{}/v1/installs/{}.json", self.cfg.api_base, a.install_id);
        let mut body = json!({ "version": self.app_version });
        if !self.device.title.is_empty() {
            body["title"] = json!(self.device.title);
        }
        if !self.device.platform_version.is_empty() {
            body["platform_version"] = json!(self.device.platform_version);
        }
        if let Ok(r) = self
            .http
            .send("PUT", &url, Some(&body), Some(&a.install_api_token))
            && (200..300).contains(&r.status)
        {
            a.synced_version = Some(self.sync_marker());
        }
    }

    /// Frees this device's activation so the key can be used elsewhere.
    pub fn deactivate(&self) -> Result<()> {
        let product = self.cfg.product()?;
        let Some(a) = load(self.dir) else {
            return Ok(());
        };
        let url = format!(
            "{}/v1/products/{product}/licenses/deactivate.json?fields=id%2Cname%2Cslug",
            self.cfg.api_base
        );
        let body =
            json!({ "uid": a.uid, "install_id": a.install_id, "license_key": a.license_key });
        let r = self
            .http
            .send("POST", &url, Some(&body), None)
            .map_err(offline_error)?;
        // 4xx: Freemius no longer has this activation, so there's nothing to free.
        if (200..300).contains(&r.status) || ((400..500).contains(&r.status) && r.status != 429) {
            clear(self.dir)
        } else {
            Err(api_error(r.status, &r.body))
        }
    }
}

/// Freemius returns some ids as numbers and some as strings.
fn as_u64(v: &Value) -> Option<u64> {
    v.as_u64()
        .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// (method, url, body, bearer)
    type Call = (String, String, Option<Value>, Option<String>);

    struct Fake {
        replies: RefCell<Vec<std::io::Result<HttpResponse>>>,
        calls: RefCell<Vec<Call>>,
    }
    impl Fake {
        fn new(replies: Vec<std::io::Result<HttpResponse>>) -> Self {
            Fake {
                replies: RefCell::new(replies.into_iter().rev().collect()),
                calls: RefCell::new(vec![]),
            }
        }
    }
    impl Http for Fake {
        fn send(
            &self,
            m: &str,
            u: &str,
            b: Option<&Value>,
            t: Option<&str>,
        ) -> std::io::Result<HttpResponse> {
            self.calls
                .borrow_mut()
                .push((m.into(), u.into(), b.cloned(), t.map(str::to_string)));
            self.replies.borrow_mut().pop().expect("unexpected request")
        }
    }
    fn ok(body: &str) -> std::io::Result<HttpResponse> {
        Ok(HttpResponse {
            status: 200,
            body: body.into(),
        })
    }
    fn status(code: u16, body: &str) -> std::io::Result<HttpResponse> {
        Ok(HttpResponse {
            status: code,
            body: body.into(),
        })
    }
    fn down() -> std::io::Result<HttpResponse> {
        Err(std::io::Error::new(
            std::io::ErrorKind::ConnectionRefused,
            "offline",
        ))
    }
    fn dev() -> Device {
        Device {
            title: "Jassim's PC".into(),
            platform_version: "Windows 11 (26100)".into(),
        }
    }
    fn cfg() -> Config {
        Config {
            product_id: Some(123),
            plan_id: Some(9),
            api_base: "https://api.test".into(),
        }
    }
    const NOW: u64 = 1_800_000_000; // 2027-01-15
    const ACTIVATED: &str = r#"{"install_id":"555","install_api_token":"tok","license_plan_name":"Pro","license_plan_id":"9","license_pricing_id":1}"#;

    #[test]
    fn activation_saves_and_reports_pro() {
        let d = tempfile::tempdir().unwrap();
        let http = Fake::new(vec![
            ok(ACTIVATED),
            ok(r#"{"expiration":"2027-12-31 23:59:59","is_cancelled":false,"plan_id":9}"#),
        ]);
        let (c, l) = (cfg(), "1.0.0");
        let lic = Licensing {
            cfg: &c,
            http: &http,
            dir: d.path(),
            app_version: l,
            device: dev(),
        };
        let a = lic.activate("  sk_ABC123xyz  ", NOW).unwrap();
        assert_eq!(
            (
                a.install_id,
                a.plan_name.as_deref(),
                a.expiration.as_deref()
            ),
            (555, Some("Pro"), Some("2027-12-31 23:59:59"))
        );
        assert_eq!(a.uid.len(), 32);

        let calls = http.calls.borrow();
        assert_eq!(calls[0].0, "POST");
        assert_eq!(
            calls[0].1,
            "https://api.test/v1/products/123/licenses/activate.json"
        );
        let body = calls[0].2.as_ref().unwrap();
        assert_eq!(body["license_key"], "sk_ABC123xyz", "key is trimmed");
        assert_eq!(body["title"], "Jassim's PC");
        assert!(
            calls[1]
                .1
                .starts_with("https://api.test/v1/products/123/installs/555/license.json?uid=")
        );
        assert!(calls[1].1.ends_with("&license_key=sk_ABC123xyz"));

        let st = super::status(&c, load(d.path()).as_ref(), NOW);
        assert!(st.is_pro(), "{st:?}");
        assert_eq!(
            st,
            LicenseStatus::Pro {
                plan: Some("Pro".into()),
                expires: Some("2027-12-31 23:59:59".into()),
                offline: false,
                key_hint: "••••3xyz".into()
            }
        );
    }

    #[test]
    fn activation_errors_are_readable_and_save_nothing() {
        let d = tempfile::tempdir().unwrap();
        let c = cfg();
        let http = Fake::new(vec![status(
            403,
            r#"{"error":{"type":"LicenseQuota","message":"License activation limit reached.","code":"license_quota"}}"#,
        )]);
        let lic = Licensing {
            cfg: &c,
            http: &http,
            dir: d.path(),
            app_version: "1",
            device: dev(),
        };
        let e = lic.activate("sk_x", NOW).unwrap_err().to_string();
        assert_eq!(
            e, "License activation limit reached.",
            "shown as-is, no internal prefix"
        );
        assert!(load(d.path()).is_none());

        let http = Fake::new(vec![down()]);
        let lic = Licensing {
            cfg: &c,
            http: &http,
            dir: d.path(),
            app_version: "1",
            device: dev(),
        };
        assert!(
            lic.activate("sk_x", NOW)
                .unwrap_err()
                .to_string()
                .contains("internet")
        );
        assert!(
            lic.activate("bad key", NOW).is_err(),
            "whitespace inside key rejected before any request"
        );
    }

    #[test]
    fn activation_survives_failed_expiry_lookup() {
        let d = tempfile::tempdir().unwrap();
        let c = cfg();
        let http = Fake::new(vec![ok(ACTIVATED), down()]);
        let lic = Licensing {
            cfg: &c,
            http: &http,
            dir: d.path(),
            app_version: "1",
            device: dev(),
        };
        assert!(lic.activate("sk_x", NOW).is_ok());
        assert!(super::status(&c, load(d.path()).as_ref(), NOW).is_pro());
    }

    fn saved(dir: &Path, f: impl FnOnce(&mut Activation)) {
        let mut a = Activation {
            license_key: "sk_live_abcd".into(),
            uid: "u".repeat(32),
            install_id: 7,
            install_api_token: "tok".into(),
            plan_id: Some(9),
            plan_name: Some("Pro".into()),
            expiration: None,
            cancelled: false,
            last_checked: NOW,
            last_ok: NOW,
            synced_version: Some("1|Windows 11 (26100)".into()),
            pricing_id: Some(42),
        };
        f(&mut a);
        save(dir, &a).unwrap();
    }

    #[test]
    fn refresh_offline_keeps_pro_within_grace_then_requires_check() {
        let d = tempfile::tempdir().unwrap();
        let c = cfg();
        saved(d.path(), |_| {});
        let http = Fake::new(vec![down()]);
        let lic = Licensing {
            cfg: &c,
            http: &http,
            dir: d.path(),
            app_version: "1",
            device: dev(),
        };
        let later = NOW + 2 * DAY;
        assert!(lic.refresh(later).is_err());
        let st = super::status(&c, load(d.path()).as_ref(), later);
        assert!(
            matches!(st, LicenseStatus::Pro { offline: true, .. }),
            "{st:?}"
        );
        let much_later = NOW + OFFLINE_GRACE + DAY;
        assert!(matches!(
            super::status(&c, load(d.path()).as_ref(), much_later),
            LicenseStatus::CheckRequired { .. }
        ));
    }

    #[test]
    fn refresh_marks_rejected_and_expired_licences() {
        let d = tempfile::tempdir().unwrap();
        let c = cfg();
        saved(d.path(), |_| {});
        let http = Fake::new(vec![status(
            404,
            r#"{"error":{"message":"License not found."}}"#,
        )]);
        let lic = Licensing {
            cfg: &c,
            http: &http,
            dir: d.path(),
            app_version: "1",
            device: dev(),
        };
        assert!(lic.refresh(NOW + DAY).is_err());
        assert!(matches!(
            super::status(&c, load(d.path()).as_ref(), NOW + DAY),
            LicenseStatus::Cancelled { .. }
        ));

        saved(d.path(), |_| {});
        let http = Fake::new(vec![ok(
            r#"{"expiration":"2026-01-01 00:00:00","is_cancelled":false}"#,
        )]);
        let lic = Licensing {
            cfg: &c,
            http: &http,
            dir: d.path(),
            app_version: "1",
            device: dev(),
        };
        lic.refresh(NOW).unwrap();
        assert!(matches!(
            super::status(&c, load(d.path()).as_ref(), NOW),
            LicenseStatus::Expired { .. }
        ));
    }

    #[test]
    fn refresh_reports_new_app_version_with_install_token() {
        let d = tempfile::tempdir().unwrap();
        let c = cfg();
        saved(d.path(), |a| a.synced_version = Some("0.9".into()));
        let http = Fake::new(vec![
            ok(r#"{"expiration":null,"is_cancelled":false}"#),
            ok("{}"),
        ]);
        let lic = Licensing {
            cfg: &c,
            http: &http,
            dir: d.path(),
            app_version: "1.0",
            device: dev(),
        };
        lic.refresh(NOW).unwrap();
        let calls = http.calls.borrow();
        assert_eq!(
            (
                calls[1].0.as_str(),
                calls[1].1.as_str(),
                calls[1].3.as_deref()
            ),
            ("PUT", "https://api.test/v1/installs/7.json", Some("tok"))
        );
        assert_eq!(
            calls[1].2.as_ref().unwrap(),
            &json!({"version": "1.0", "title": "Jassim's PC", "platform_version": "Windows 11 (26100)"})
        );
        assert_eq!(
            load(d.path()).unwrap().synced_version.as_deref(),
            Some("1.0|Windows 11 (26100)")
        );
    }

    #[test]
    fn no_resync_when_nothing_changed_and_resync_after_os_upgrade() {
        let d = tempfile::tempdir().unwrap();
        let c = cfg();
        saved(d.path(), |_| {});
        let valid = r#"{"expiration":null,"is_cancelled":false}"#;
        let http = Fake::new(vec![ok(valid)]);
        let lic = Licensing {
            cfg: &c,
            http: &http,
            dir: d.path(),
            app_version: "1",
            device: dev(),
        };
        lic.refresh(NOW).unwrap();
        assert_eq!(http.calls.borrow().len(), 1, "same version and OS: no PUT");

        let http = Fake::new(vec![ok(valid), ok("{}")]);
        let upgraded = Device {
            title: "Jassim's PC".into(),
            platform_version: "Windows 12".into(),
        };
        let lic = Licensing {
            cfg: &c,
            http: &http,
            dir: d.path(),
            app_version: "1",
            device: upgraded,
        };
        lic.refresh(NOW).unwrap();
        assert_eq!(http.calls.borrow()[1].0, "PUT");
    }

    #[test]
    fn renewal_link_keeps_the_same_key() {
        let d = tempfile::tempdir().unwrap();
        saved(d.path(), |a| a.license_key = "sk_a+b c".into());
        let a = load(d.path()).unwrap();
        assert_eq!(
            cfg().renewal_url(&a).unwrap(),
            "https://checkout.freemius.com/product/123/plan/9/?license_key=sk_a%2Bb%20c&pricing_id=42"
        );
        let none = Config {
            product_id: None,
            plan_id: None,
            api_base: String::new(),
        };
        assert!(none.renewal_url(&a).is_none());
    }

    #[test]
    fn deactivate_clears_on_success_and_on_unknown_install_but_not_offline() {
        let d = tempfile::tempdir().unwrap();
        let c = cfg();
        saved(d.path(), |_| {});
        let http = Fake::new(vec![down()]);
        let lic = Licensing {
            cfg: &c,
            http: &http,
            dir: d.path(),
            app_version: "1",
            device: dev(),
        };
        assert!(lic.deactivate().is_err());
        assert!(
            load(d.path()).is_some(),
            "kept when the server can't be reached"
        );

        let http = Fake::new(vec![ok("{}")]);
        let lic = Licensing {
            cfg: &c,
            http: &http,
            dir: d.path(),
            app_version: "1",
            device: dev(),
        };
        lic.deactivate().unwrap();
        assert!(load(d.path()).is_none());
        let call = &http.calls.borrow()[0];
        assert_eq!(
            call.1,
            "https://api.test/v1/products/123/licenses/deactivate.json?fields=id%2Cname%2Cslug"
        );
        assert_eq!(call.2.as_ref().unwrap()["install_id"], 7);
    }

    #[test]
    fn not_configured_build_never_calls_out() {
        let d = tempfile::tempdir().unwrap();
        let c = Config {
            product_id: None,
            plan_id: None,
            api_base: "x".into(),
        };
        let http = Fake::new(vec![]);
        let lic = Licensing {
            cfg: &c,
            http: &http,
            dir: d.path(),
            app_version: "1",
            device: dev(),
        };
        assert!(lic.activate("sk_x", NOW).is_err());
        assert_eq!(super::status(&c, None, NOW), LicenseStatus::NotConfigured);
        assert!(c.checkout_url().is_none());
        assert_eq!(
            cfg().checkout_url().unwrap(),
            "https://checkout.freemius.com/app/123/plan/9/"
        );
    }

    #[test]
    fn dates_uid_and_helpers() {
        assert_eq!(parse_expiration("1970-01-01 00:00:00"), Some(0));
        assert_eq!(parse_expiration("2027-01-15 08:00:00"), Some(1_800_000_000));
        assert_eq!(parse_expiration("2024-02-29 12:00:00"), Some(1_709_208_000));
        assert_eq!(parse_expiration("not a date"), None);
        assert_eq!(enc("a b&c=d/é"), "a%20b%26c%3Dd%2F%C3%A9");
        assert_eq!(key_hint("ab"), "••••ab");
        let d = tempfile::tempdir().unwrap();
        let (a, b) = (device_uid(d.path()).unwrap(), device_uid(d.path()).unwrap());
        assert_eq!(a, b, "stable across calls");
        assert!(a.len() == 32 && a.bytes().all(|c| c.is_ascii_hexdigit()));
    }

    #[cfg(unix)]
    #[test]
    fn licence_file_is_private() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        saved(d.path(), |_| {});
        let mode = std::fs::metadata(d.path().join("license.json"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}

#[cfg(test)]
mod wire_format {
    use super::*;

    #[test]
    fn status_serializes_for_the_ui() {
        let s = LicenseStatus::Pro {
            plan: Some("Pro".into()),
            expires: None,
            offline: false,
            key_hint: "••••abcd".into(),
        };
        assert_eq!(
            serde_json::to_value(&s).unwrap(),
            serde_json::json!({"state":"pro","plan":"Pro","expires":null,"offline":false,"keyHint":"••••abcd"})
        );
        assert_eq!(
            serde_json::to_value(LicenseStatus::CheckRequired {
                key_hint: "x".into()
            })
            .unwrap()["state"],
            "checkRequired"
        );
    }

    #[test]
    fn error_messages_are_plain_and_actionable() {
        let m = |code, body: &str| api_error(code, body).to_string();
        assert_eq!(
            m(404, r#"{"error":{"message":"License not found."}}"#),
            "License not found. Check the key in your purchase email and try again."
        );
        assert_eq!(
            m(
                403,
                r#"{"error":{"message":"License activation limit reached"}}"#
            ),
            "License activation limit reached."
        );
        assert_eq!(
            m(502, "<html>bad gateway</html>"),
            "The licence server returned an error (HTTP 502). This is a problem on the licence server. Try again later."
        );
        assert_eq!(
            m(429, "{}"),
            "The licence server returned an error (HTTP 429). Too many attempts. Wait a minute and try again."
        );
        let off = offline_error(std::io::Error::new(
            std::io::ErrorKind::TimedOut,
            "timed out",
        ))
        .to_string();
        assert!(
            off.starts_with("Couldn't reach the licence server")
                && !off.contains("refused:")
                && !off.contains("invalid input")
        );
    }
}
