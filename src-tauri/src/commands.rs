//! Thin `#[tauri::command]` layer: validate input, call the scheduler or the
//! database, return fast. All long work happens in the scheduler.

use crate::db::{self, NewBatch};
use crate::model::{Job, NewJob, Settings};
use crate::scheduler::Scheduler;
use crate::ytdlp::{self, args::Preset, process};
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
    pub output_dir: String,
    pub preset: Preset,
    pub entries: Vec<NewJob>,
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
    let batch = NewBatch {
        source_url: url,
        platform: "youtube",
        kind: "single",
        title: None,
        output_dir: &req.output_dir,
        preset: req.preset,
        index_width: 2,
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
}

#[tauri::command]
pub async fn engine_status() -> Result<EngineStatus, String> {
    let bin_dir = ytdlp::bin_dir().map_err(err)?;
    let ytdlp_version = match ytdlp::ytdlp_path() {
        Ok(p) => process::output_of(&p, &["--version"]).await.map(|s| s.trim().to_string()),
        Err(_) => None,
    };
    let ffmpeg_version = match ytdlp::ffmpeg_path() {
        Ok(p) => process::output_of(&p, &["-version"]).await.and_then(|s| {
            // "ffmpeg version N-1234-g... Copyright ..." → "N-1234-g..."
            s.lines().next().and_then(|l| l.split_whitespace().nth(2)).map(String::from)
        }),
        Err(_) => None,
    };
    Ok(EngineStatus { ytdlp_version, ffmpeg_version, bin_dir: bin_dir.display().to_string() })
}
