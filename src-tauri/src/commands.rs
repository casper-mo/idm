//! Thin `#[tauri::command]` layer: validate input, call the scheduler or the
//! database, return fast. All long work happens in the scheduler.

use crate::cookies;
use crate::engine::{self, EngineUpdate};
use crate::db::{self, CookieInfo, NewBatch};
use crate::model::{Job, NewJob, Settings};
use crate::scheduler::Scheduler;
use crate::ytdlp::{self, args::Preset, probe, process};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

type Sched<'a> = State<'a, Arc<Scheduler>>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddBatchRequest {
    pub source_url: String,
    /// The folder the user picked; playlists get a subfolder inside it.
    pub output_dir: String,
    pub preset: Preset,
    /// "single" | "playlist"
    pub kind: String,
    pub title: Option<String>,
    /// Total playlist size, for the zero-padding of "07 - Title".
    pub playlist_count: Option<usize>,
    pub entries: Vec<NewJob>,
}

/// Fetches a link's title and entries for the preview checklist.
#[tauri::command]
pub async fn probe_url(sched: Sched<'_>, url: String, output_dir: String) -> Result<probe::ProbeResult, String> {
    let url = url.trim().to_string();
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err("Please paste a full link that starts with https://".into());
    }
    let exe = ytdlp::ytdlp_path().map_err(err)?;
    let cookie_src = cookies::for_platform(&sched.db(), &sched.settings(), probe::detect_platform(&url));
    let args = probe::probe_args(&url, &cookie_src);
    let run = process::command(&exe, &args).output();
    let out = tokio::time::timeout(std::time::Duration::from_secs(180), run)
        .await
        .map_err(|_| "Timed out reading the link. Check your connection and try again.".to_string())?
        .map_err(|e| format!("Could not start yt-dlp: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let hint = match ytdlp::errors::classify(&stderr) {
            ytdlp::errors::ErrorCode::LoginRequired => "\n\nThis link needs a login: import cookies for this site in Settings → Accounts.",
            ytdlp::errors::ErrorCode::ExtractorOutdated => "\n\nThe site may have changed: try updating the download engine in Settings.",
            _ => "",
        };
        return Err(format!("{}{hint}", ytdlp::errors::summary(&stderr)));
    }
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).map_err(|e| format!("Unexpected yt-dlp output: {e}"))?;
    let result = probe::parse_probe(&json, &url, std::path::Path::new(&output_dir));
    if result.entries.is_empty() {
        return Err("No videos found at this link.".into());
    }
    Ok(result)
}

#[tauri::command]
pub fn add_batch(sched: Sched, req: AddBatchRequest) -> Result<Vec<String>, String> {
    let url = req.source_url.trim();
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err("Please paste a full link that starts with https://".into());
    }
    if req.entries.is_empty() {
        return Err("Nothing selected to download.".into());
    }
    let output_dir = PathBuf::from(&req.output_dir);
    if !output_dir.is_dir() {
        return Err(format!("Folder not found: {}", output_dir.display()));
    }
    let kind = if req.kind == "playlist" { "playlist" } else { "single" };
    let dir = probe::target_dir(&output_dir, kind, req.title.as_deref());
    let dir = dir.to_string_lossy();
    let batch = NewBatch {
        source_url: url,
        platform: probe::detect_platform(url),
        kind,
        title: req.title.as_deref(),
        output_dir: &dir,
        preset: req.preset,
        index_width: probe::index_width(req.playlist_count.unwrap_or(req.entries.len())),
    };
    let (_, ids) = db::insert_batch(&mut sched.db(), &batch, &req.entries).map_err(err)?;
    for id in &ids {
        sched.emit_job(id);
    }
    sched.wake();
    Ok(ids)
}

#[tauri::command]
pub fn list_jobs(sched: Sched, history: bool) -> Result<Vec<Job>, String> {
    db::list_jobs(&sched.db(), history).map_err(err)
}

#[tauri::command]
pub fn pause_job(sched: Sched, id: String) {
    sched.pause(&id);
}

#[tauri::command]
pub fn resume_job(sched: Sched, id: String) {
    sched.requeue(&id);
}

#[tauri::command]
pub fn retry_job(sched: Sched, id: String) {
    sched.requeue(&id);
}

#[tauri::command]
pub fn cancel_job(sched: Sched, id: String) {
    sched.cancel(&id);
}

#[tauri::command]
pub fn remove_job(sched: Sched, id: String) -> Result<(), String> {
    sched.remove(&id)
}

#[tauri::command]
pub fn pause_all(sched: Sched) {
    sched.pause_all();
}

#[tauri::command]
pub fn resume_all(sched: Sched) {
    sched.resume_all();
}

#[tauri::command]
pub fn clear_history(sched: Sched) -> Result<(), String> {
    db::clear_history(&sched.db()).map_err(err)
}

#[tauri::command]
pub fn get_settings(sched: Sched) -> Settings {
    sched.settings()
}

#[tauri::command]
pub fn set_settings(sched: Sched, settings: Settings) -> Result<Settings, String> {
    db::save_settings(&sched.db(), &settings).map_err(err)?;
    sched.wake(); // concurrency may have changed
    Ok(sched.settings())
}

fn job_file(sched: &Scheduler, id: &str) -> Result<PathBuf, String> {
    let job = db::get_job(&sched.db(), id).map_err(err)?.ok_or("Download not found")?;
    let path = PathBuf::from(job.file_path.ok_or("This download has no file")?);
    if !path.exists() {
        return Err(format!("File not found: {} (moved or deleted?)", path.display()));
    }
    Ok(path)
}

/// Opens a downloaded file with its default app. Done in Rust (not via the
/// opener JS API) so the webview never needs an "open any path" scope.
#[tauri::command]
pub fn open_file(app: AppHandle, sched: Sched, id: String) -> Result<(), String> {
    let path = job_file(&sched, &id)?;
    app.opener()
        .open_path(path.to_string_lossy(), None::<&str>)
        .map_err(err)
}

#[tauri::command]
pub fn reveal_in_folder(app: AppHandle, sched: Sched, id: String) -> Result<(), String> {
    let path = job_file(&sched, &id)?;
    app.opener().reveal_item_in_dir(path).map_err(err)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineStatus {
    pub ytdlp_version: Option<String>,
    pub ffmpeg_version: Option<String>,
    pub bin_dir: String,
    pub ytdlp_path: Option<String>,
    pub self_updating: bool,
}

#[tauri::command]
pub async fn engine_status() -> Result<EngineStatus, String> {
    let bin_dir = ytdlp::bin_dir().map_err(err)?;
    let ytdlp = ytdlp::ytdlp_path().ok();
    let ytdlp_version = match &ytdlp {
        Some(p) => process::output_of(p, &["--version"]).await.map(|s| s.trim().to_string()),
        None => None,
    };
    let ffmpeg_version = match ytdlp::ffmpeg_path() {
        Ok(p) => process::output_of(&p, &["-version"]).await.and_then(|s| {
            // "ffmpeg version N-1234-g... Copyright ..." → "N-1234-g..."
            s.lines().next().and_then(|l| l.split_whitespace().nth(2)).map(String::from)
        }),
        Err(_) => None,
    };
    Ok(EngineStatus {
        ytdlp_version,
        ffmpeg_version,
        bin_dir: bin_dir.display().to_string(),
        self_updating: ytdlp.as_deref().is_some_and(ytdlp::is_engine_copy),
        ytdlp_path: ytdlp.map(|p| p.display().to_string()),
    })
}

/// Updates yt-dlp now (Settings button, or after an "extractor outdated" error).
#[tauri::command]
pub async fn update_engine(app: AppHandle, sched: Sched<'_>) -> Result<EngineUpdate, String> {
    let result = engine::update(&app).await;
    let mut s = sched.settings();
    s.engine_last_check = Some(crate::model::now_ms());
    db::save_settings(&sched.db(), &s).map_err(err)?;
    Ok(result)
}

#[tauri::command]
pub fn import_cookies(sched: Sched, platform: String, file_path: String) -> Result<Vec<CookieInfo>, String> {
    let dest = cookies::import(sched.data_dir(), &platform, std::path::Path::new(&file_path))?;
    db::set_cookies(&sched.db(), &platform, &dest.to_string_lossy()).map_err(err)?;
    db::list_cookies(&sched.db()).map_err(err)
}

#[tauri::command]
pub fn list_cookies(sched: Sched) -> Result<Vec<CookieInfo>, String> {
    db::list_cookies(&sched.db()).map_err(err)
}

#[tauri::command]
pub fn remove_cookies(sched: Sched, platform: String) -> Result<Vec<CookieInfo>, String> {
    if let Some(path) = db::remove_cookies(&sched.db(), &platform).map_err(err)? {
        let _ = std::fs::remove_file(path);
    }
    db::list_cookies(&sched.db()).map_err(err)
}
