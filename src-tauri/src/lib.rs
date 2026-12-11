// Copyright (c) 2026 Jassim T Mohammad (Jeem Plugins). All rights reserved.
// SPDX-License-Identifier: LicenseRef-Sweepr-SAL-1.0

//! Tauri shell: thin, async command wrappers around `sweepr_core`.
//! All heavy work runs on the blocking pool so the UI never freezes.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use sweepr_core::fsutil::{CleanReport, FileEntry};
use sweepr_core::junk::{self, Category, CategoryReport};
use sweepr_core::licensing::{
    self, Config as LicenseConfig, Device, Http, HttpResponse, LicenseStatus, Licensing,
};
use sweepr_core::ops::{self, DeleteMode, DupeSelection};
use sweepr_core::{CancelToken, Capabilities, CoreError, dupes, large, shred, startup, system};
use tauri::{Manager, State};
use tauri_plugin_opener::OpenerExt;

type CmdResult<T> = Result<T, CoreError>;

struct AppState {
    /// One token per running task. A single shared token used to be reset by
    /// each new task, which could silently undo a Cancel the user had pressed.
    running: Mutex<Vec<CancelToken>>,
    categories: Vec<Category>,
    license: LicenseConfig,
    /// Folder holding license.json (the app's config dir).
    license_dir: PathBuf,
    http: UreqHttp,
}

// ---------------------------------------------------------------- licensing

/// Real HTTP for licensing: TLS with the OS trust store, so it works behind
/// corporate proxies; 4xx/5xx come back as responses, not errors.
#[derive(Clone)]
struct UreqHttp(ureq::Agent);

impl UreqHttp {
    fn new() -> Self {
        use ureq::tls::{RootCerts, TlsConfig};
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(20)))
            .user_agent(format!("Sweepr/{}", env!("CARGO_PKG_VERSION")))
            .tls_config(
                TlsConfig::builder()
                    .root_certs(RootCerts::PlatformVerifier)
                    .build(),
            )
            .build()
            .into();
        UreqHttp(agent)
    }
}

impl Http for UreqHttp {
    fn send(
        &self,
        method: &str,
        url: &str,
        body: Option<&serde_json::Value>,
        bearer: Option<&str>,
    ) -> std::io::Result<HttpResponse> {
        let auth = bearer.map(|t| format!("Bearer {t}"));
        let res = match method {
            "GET" => {
                let mut r = self.0.get(url);
                if let Some(a) = &auth {
                    r = r.header("Authorization", a);
                }
                r.call()
            }
            "POST" | "PUT" => {
                let mut r = if method == "POST" {
                    self.0.post(url)
                } else {
                    self.0.put(url)
                };
                if let Some(a) = &auth {
                    r = r.header("Authorization", a);
                }
                r.send_json(body.cloned().unwrap_or(serde_json::Value::Null))
            }
            m => return Err(std::io::Error::other(format!("unsupported method {m}"))),
        };
        let mut resp = res.map_err(std::io::Error::other)?;
        let status = resp.status().as_u16();
        let body = resp
            .body_mut()
            .with_config()
            .limit(1024 * 1024)
            .read_to_string()
            .unwrap_or_default();
        Ok(HttpResponse { status, body })
    }
}

/// Name and OS version reported to Freemius for this install.
fn this_device() -> Device {
    Device {
        title: sysinfo::System::host_name().unwrap_or_else(|_| "Sweepr device".into()),
        platform_version: sysinfo::System::long_os_version().unwrap_or_default(),
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct LicenseInfo {
    status: LicenseStatus,
    can_buy: bool,
    /// A renewal link that keeps the same licence key is available.
    can_renew: bool,
}

fn license_info(state: &AppState) -> LicenseInfo {
    let act = licensing::load(&state.license_dir);
    LicenseInfo {
        status: licensing::status(&state.license, act.as_ref(), now()),
        can_buy: state.license.checkout_url().is_some(),
        can_renew: act
            .as_ref()
            .is_some_and(|a| state.license.renewal_url(a).is_some()),
    }
}

/// Runs a licensing action on the blocking pool (it does network I/O).
async fn with_licensing<T: Send + 'static>(
    state: &State<'_, AppState>,
    f: impl FnOnce(&Licensing<'_, UreqHttp>) -> CmdResult<T> + Send + 'static,
) -> CmdResult<T> {
    let (cfg, dir, http) = (
        state.license.clone(),
        state.license_dir.clone(),
        state.http.clone(),
    );
    tauri::async_runtime::spawn_blocking(move || {
        let lic = Licensing {
            cfg: &cfg,
            http: &http,
            dir: &dir,
            app_version: env!("CARGO_PKG_VERSION"),
            device: this_device(),
        };
        f(&lic)
    })
    .await
    .map_err(|e| CoreError::Invalid(format!("background task failed: {e}")))?
}

#[tauri::command]
fn license_status(state: State<'_, AppState>) -> LicenseInfo {
    license_info(&state)
}

/// Re-checks with Freemius when due (or when `force`). Being offline isn't an
/// error here: the status reports it and Pro keeps working within the grace period.
#[tauri::command]
async fn license_refresh(state: State<'_, AppState>, force: bool) -> CmdResult<LicenseInfo> {
    let due = licensing::load(&state.license_dir)
        .is_some_and(|a| force || licensing::needs_check(&a, now()));
    if due && state.license.configured() {
        let _ = with_licensing(&state, |l| l.refresh(now())).await;
    }
    Ok(license_info(&state))
}

#[tauri::command]
async fn license_activate(state: State<'_, AppState>, key: String) -> CmdResult<LicenseInfo> {
    with_licensing(&state, move |l| l.activate(&key, now()).map(|_| ())).await?;
    Ok(license_info(&state))
}

#[tauri::command]
async fn license_deactivate(state: State<'_, AppState>) -> CmdResult<LicenseInfo> {
    with_licensing(&state, |l| l.deactivate()).await?;
    Ok(license_info(&state))
}

/// Opens Freemius checkout in the user's browser. The URL is built here from
/// the baked-in product/plan IDs; the UI can't open arbitrary links.
#[tauri::command]
fn open_checkout(app: tauri::AppHandle, state: State<'_, AppState>) -> CmdResult<()> {
    let url = state.license.checkout_url().ok_or_else(|| {
        CoreError::Unsupported("purchasing isn't configured in this build".into())
    })?;
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| CoreError::Invalid(format!("couldn't open the browser: {e}")))
}

impl AppState {
    fn running(&self) -> std::sync::MutexGuard<'_, Vec<CancelToken>> {
        // A panic while holding this lock can't leave the Vec inconsistent.
        self.running.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Runs `f` on the blocking pool with its own cancel token, registered so the
/// `cancel` command can reach it until it finishes.
async fn blocking<T: Send + 'static>(
    state: &State<'_, AppState>,
    f: impl FnOnce(CancelToken) -> CmdResult<T> + Send + 'static,
) -> CmdResult<T> {
    let token = CancelToken::new();
    state.running().push(token.clone());
    let task_token = token.clone();
    let out = tauri::async_runtime::spawn_blocking(move || f(task_token)).await;
    state.running().retain(|t| !t.same_as(&token));
    out.map_err(|e| CoreError::Invalid(format!("background task failed: {e}")))?
}

#[tauri::command]
fn capabilities() -> Capabilities {
    sweepr_core::capabilities()
}

#[tauri::command]
async fn system_info() -> CmdResult<system::SystemInfo> {
    tauri::async_runtime::spawn_blocking(system::system_info)
        .await
        .map_err(|e| CoreError::Invalid(e.to_string()))
}

#[tauri::command]
fn cancel(state: State<'_, AppState>) {
    for t in state.running().iter() {
        t.cancel();
    }
}

#[tauri::command]
async fn scan_junk(state: State<'_, AppState>) -> CmdResult<Vec<CategoryReport>> {
    let cats = state.categories.clone();
    blocking(&state, move |t| junk::scan(&cats, &t)).await
}

#[tauri::command]
async fn clean_junk(state: State<'_, AppState>, ids: Vec<String>) -> CmdResult<CleanReport> {
    let cats = junk::select(&state.categories, &ids)?;
    blocking(&state, move |t| junk::clean(&cats, &t)).await
}

#[tauri::command]
async fn find_large(
    state: State<'_, AppState>,
    root: PathBuf,
    min_mb: u64,
    limit: usize,
    include_hidden: bool,
) -> CmdResult<Vec<FileEntry>> {
    let limit = limit.clamp(1, 2000);
    blocking(&state, move |t| {
        large::find_large(
            &root,
            min_mb.saturating_mul(1024 * 1024),
            limit,
            include_hidden,
            &t,
        )
    })
    .await
}

#[tauri::command]
async fn find_duplicates(
    state: State<'_, AppState>,
    root: PathBuf,
    min_kb: u64,
    include_hidden: bool,
) -> CmdResult<Vec<dupes::DupeGroup>> {
    blocking(&state, move |t| {
        dupes::find_duplicates(&root, min_kb.saturating_mul(1024), include_hidden, &t)
    })
    .await
}

#[tauri::command]
async fn delete_files(
    state: State<'_, AppState>,
    root: PathBuf,
    paths: Vec<PathBuf>,
    mode: DeleteMode,
) -> CmdResult<CleanReport> {
    blocking(&state, move |t| ops::delete_paths(&root, &paths, mode, &t)).await
}

#[tauri::command]
async fn delete_duplicates(
    state: State<'_, AppState>,
    root: PathBuf,
    selections: Vec<DupeSelection>,
    mode: DeleteMode,
) -> CmdResult<CleanReport> {
    blocking(&state, move |t| {
        ops::delete_duplicates(&root, &selections, mode, &t)
    })
    .await
}

#[tauri::command]
async fn list_startup() -> CmdResult<Vec<startup::StartupItem>> {
    tauri::async_runtime::spawn_blocking(startup::list)
        .await
        .map_err(|e| CoreError::Invalid(e.to_string()))?
}

#[tauri::command]
fn set_startup_enabled(id: String, enabled: bool) -> CmdResult<()> {
    startup::set_enabled(&id, enabled)
}

#[tauri::command]
async fn shred_files(
    state: State<'_, AppState>,
    paths: Vec<PathBuf>,
    passes: u8,
) -> CmdResult<CleanReport> {
    blocking(&state, move |t| shred::shred_paths(&paths, passes, &t)).await
}

/// Opens Freemius checkout to renew or upgrade the saved licence, keeping its key.
#[tauri::command]
fn open_renewal(app: tauri::AppHandle, state: State<'_, AppState>) -> CmdResult<()> {
    let url = licensing::load(&state.license_dir)
        .and_then(|a| state.license.renewal_url(&a))
        .ok_or_else(|| {
            CoreError::Unsupported("there's no licence to renew on this computer".into())
        })?;
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| CoreError::Invalid(format!("couldn't open the browser: {e}")))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let mut categories = junk::default_categories();
            // On mobile the app's own cache is the only junk we're allowed to reach.
            if cfg!(mobile)
                && let Ok(dir) = app.path().app_cache_dir()
            {
                std::fs::create_dir_all(&dir).ok();
                categories.push(Category::app_cache(dir));
                junk::assign_exclusions(&mut categories);
            }
            let license_dir = app
                .path()
                .app_config_dir()
                .unwrap_or_else(|_| std::env::temp_dir().join("sweepr"));
            app.manage(AppState {
                running: Mutex::new(Vec::new()),
                categories,
                license: LicenseConfig::from_build(),
                license_dir,
                http: UreqHttp::new(),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            capabilities,
            system_info,
            cancel,
            scan_junk,
            clean_junk,
            find_large,
            find_duplicates,
            delete_files,
            delete_duplicates,
            list_startup,
            set_startup_enabled,
            shred_files,
            license_status,
            license_refresh,
            license_activate,
            license_deactivate,
            open_checkout,
            open_renewal,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Sweepr");
}
