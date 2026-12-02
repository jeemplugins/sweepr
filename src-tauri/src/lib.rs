// Copyright (c) 2026 Jassim T Mohammad (Jeem Plugins). All rights reserved.
// SPDX-License-Identifier: LicenseRef-Sweepr-SAL-1.0

//! Tauri shell: thin, async command wrappers around `sweepr_core`.
//! All heavy work runs on the blocking pool so the UI never freezes.

use std::path::PathBuf;
use sweepr_core::fsutil::{CleanReport, FileEntry};
use sweepr_core::junk::{self, Category, CategoryReport};
use sweepr_core::ops::{self, DeleteMode, DupeSelection};
use sweepr_core::{CancelToken, Capabilities, CoreError, dupes, large, shred, startup, system};
use tauri::{Manager, State};

type CmdResult<T> = Result<T, CoreError>;

struct AppState {
    cancel: CancelToken,
    categories: Vec<Category>,
}

/// Runs `f` on the blocking pool with a fresh (reset) cancel token.
async fn blocking<T: Send + 'static>(
    state: &State<'_, AppState>,
    f: impl FnOnce(CancelToken) -> CmdResult<T> + Send + 'static,
) -> CmdResult<T> {
    let token = state.cancel.clone();
    token.reset();
    tauri::async_runtime::spawn_blocking(move || f(token))
        .await
        .map_err(|e| CoreError::Invalid(format!("background task failed: {e}")))?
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
    state.cancel.cancel();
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
    blocking(&state, move |_| ops::delete_paths(&root, &paths, mode)).await
}

#[tauri::command]
async fn delete_duplicates(
    state: State<'_, AppState>,
    root: PathBuf,
    selections: Vec<DupeSelection>,
    mode: DeleteMode,
) -> CmdResult<CleanReport> {
    blocking(&state, move |_| {
        ops::delete_duplicates(&root, &selections, mode)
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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let mut categories = junk::default_categories();
            // On mobile the app's own cache is the only junk we're allowed to reach.
            if cfg!(mobile)
                && let Ok(dir) = app.path().app_cache_dir()
            {
                std::fs::create_dir_all(&dir).ok();
                categories.push(Category::app_cache(dir));
            }
            app.manage(AppState {
                cancel: CancelToken::new(),
                categories,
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
        ])
        .run(tauri::generate_context!())
        .expect("error while running Sweepr");
}
