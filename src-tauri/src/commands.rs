//! Thin `#[tauri::command]` layer: validate input, call the scheduler or the
//! database, return fast. All long work happens in the scheduler.

//!
//! Every command is `async`: Tauri runs non-async commands on the UI thread,
//! so one that waits for the database would freeze the window.

use crate::cookies;
use crate::db::{self, CookieInfo};
use crate::engine::{self, EngineUpdate};
use crate::model::{Job, Settings};
use crate::scheduler::Scheduler;
use crate::service::{self, AddBatchRequest};
use crate::ytdlp::{self, probe, process};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

type Sched<'a> = State<'a, Arc<Scheduler>>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// Fetches a link's title and entries for the preview checklist.
#[tauri::command]
pub async fn probe_url(sched: Sched<'_>, url: String, output_dir: String) -> Result<probe::ProbeResult, String> {
    service::probe_link(&sched, &url, &output_dir).await
}

#[tauri::command]
pub async fn add_batch(sched: Sched<'_>, req: AddBatchRequest) -> Result<Vec<String>, String> {
    service::add_batch(&sched, &req)
}

#[tauri::command]
pub async fn list_jobs(sched: Sched<'_>, history: bool) -> Result<Vec<Job>, String> {
    db::list_jobs(&sched.db(), history).map_err(err)
}

#[tauri::command]
pub async fn pause_job(sched: Sched<'_>, id: String) -> Result<(), String> {
    sched.pause(&id);
    Ok(())
}

#[tauri::command]
pub async fn resume_job(sched: Sched<'_>, id: String) -> Result<(), String> {
    sched.requeue(&id);
    Ok(())
}

#[tauri::command]
pub async fn retry_job(sched: Sched<'_>, id: String) -> Result<(), String> {
    sched.requeue(&id);
    Ok(())
}

#[tauri::command]
pub async fn cancel_job(sched: Sched<'_>, id: String) -> Result<(), String> {
    sched.cancel(&id);
    Ok(())
}

#[tauri::command]
pub async fn retry_subtitles(sched: Sched<'_>, id: String) -> Result<(), String> {
    let s = sched.inner().clone();
    tauri::async_runtime::spawn(s.fetch_subtitles(id));
    Ok(())
}

#[tauri::command]
pub async fn remove_job(sched: Sched<'_>, id: String) -> Result<(), String> {
    sched.remove(&id)
}

#[tauri::command]
pub async fn pause_all(sched: Sched<'_>) -> Result<(), String> {
    sched.pause_all();
    Ok(())
}

#[tauri::command]
pub async fn resume_all(sched: Sched<'_>) -> Result<(), String> {
    sched.resume_all();
    Ok(())
}

#[tauri::command]
pub async fn clear_history(sched: Sched<'_>) -> Result<(), String> {
    db::clear_history(&sched.db()).map_err(err)
}

#[tauri::command]
pub async fn get_settings(sched: Sched<'_>) -> Result<Settings, String> {
    Ok(sched.settings())
}

#[tauri::command]
pub async fn set_settings(sched: Sched<'_>, settings: Settings) -> Result<Settings, String> {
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
pub async fn open_file(app: AppHandle, sched: Sched<'_>, id: String) -> Result<(), String> {
    let path = job_file(&sched, &id)?;
    app.opener()
        .open_path(path.to_string_lossy(), None::<&str>)
        .map_err(err)
}

#[tauri::command]
pub async fn reveal_in_folder(app: AppHandle, sched: Sched<'_>, id: String) -> Result<(), String> {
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
pub async fn import_cookies(sched: Sched<'_>, platform: String, file_path: String) -> Result<Vec<CookieInfo>, String> {
    let dest = cookies::import(sched.data_dir(), &platform, std::path::Path::new(&file_path))?;
    db::set_cookies(&sched.db(), &platform, &dest.to_string_lossy()).map_err(err)?;
    db::list_cookies(&sched.db()).map_err(err)
}

#[tauri::command]
pub async fn list_cookies(sched: Sched<'_>) -> Result<Vec<CookieInfo>, String> {
    db::list_cookies(&sched.db()).map_err(err)
}

#[tauri::command]
pub async fn remove_cookies(sched: Sched<'_>, platform: String) -> Result<Vec<CookieInfo>, String> {
    if let Some(path) = db::remove_cookies(&sched.db(), &platform).map_err(err)? {
        let _ = std::fs::remove_file(path);
    }
    db::list_cookies(&sched.db()).map_err(err)
}
