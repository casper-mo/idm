//! Thin `#[tauri::command]` layer: validate input, hand off, return fast.

use crate::jobs;
use crate::ytdlp::{self, args::{download_args, DownloadRequest, Preset}};
use serde::Serialize;
use std::path::PathBuf;
use tauri::AppHandle;

#[tauri::command]
pub async fn start_download(
    app: AppHandle,
    url: String,
    output_dir: String,
    preset: Preset,
) -> Result<String, String> {
    let url = url.trim().to_string();
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err("Please paste a full link that starts with https://".into());
    }
    let output_dir = PathBuf::from(output_dir);
    if !output_dir.is_dir() {
        return Err(format!("Folder not found: {}", output_dir.display()));
    }

    let exe = ytdlp::ytdlp_path().map_err(|e| e.to_string())?;
    if !exe.exists() {
        return Err(format!(
            "yt-dlp is missing at {}. Run `npm run fetch-binaries`, then restart `npm run tauri dev`.",
            exe.display()
        ));
    }
    let bin_dir = ytdlp::bin_dir().map_err(|e| e.to_string())?;

    let args = download_args(&DownloadRequest {
        url: &url,
        output_dir: &output_dir,
        preset,
        ffmpeg_dir: &bin_dir,
        index_prefix: None,
    });

    let id = uuid::Uuid::new_v4().to_string();
    tauri::async_runtime::spawn(jobs::run(app, id.clone(), exe, args));
    Ok(id)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineStatus {
    pub ytdlp_version: Option<String>,
    pub ffmpeg_version: Option<String>,
    pub bin_dir: String,
}

async fn first_line_of(exe: PathBuf, arg: &str) -> Option<String> {
    let out = jobs::build_command(&exe, &[arg.to_string()]).output().await.ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8_lossy(&out.stdout).lines().next().map(|l| l.trim().to_string())
}

#[tauri::command]
pub async fn engine_status() -> Result<EngineStatus, String> {
    let bin_dir = ytdlp::bin_dir().map_err(|e| e.to_string())?;
    let ytdlp_version = match ytdlp::ytdlp_path() {
        Ok(p) => first_line_of(p, "--version").await,
        Err(_) => None,
    };
    let ffmpeg_version = match ytdlp::ffmpeg_path() {
        Ok(p) => first_line_of(p, "-version").await.map(|l| {
            // "ffmpeg version N-1234-g... Copyright ..." → "N-1234-g..."
            l.split_whitespace().nth(2).unwrap_or(&l).to_string()
        }),
        Err(_) => None,
    };
    Ok(EngineStatus { ytdlp_version, ffmpeg_version, bin_dir: bin_dir.display().to_string() })
}
