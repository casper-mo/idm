//! Keeps yt-dlp current. YouTube and friends change often and an old yt-dlp
//! simply stops working, so the app runs a copy in
//! `%LOCALAPPDATA%\com.caspermo.idm\bin\` that it can update without admin
//! rights (`yt-dlp -U`). The copy bundled with the installer is the seed.

use crate::ytdlp::{self, process};
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter};

pub const EVT_ENGINE: &str = "engine:update";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineUpdate {
    /// checking | updated | up_to_date | failed
    pub state: String,
    pub version: Option<String>,
    pub message: Option<String>,
}

pub fn engine_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("bin")
}

async fn version_of(exe: &Path) -> Option<String> {
    process::output_of(exe, &["--version"]).await.map(|s| s.trim().to_string())
}

/// Copies the bundled yt-dlp into the engine folder if it's missing or older
/// (versions are dates like 2026.12.06, so string order is date order).
pub async fn ensure_copy(data_dir: &Path) -> Result<PathBuf, String> {
    let dir = engine_dir(data_dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let target = dir.join(ytdlp::exe_name("yt-dlp"));
    let bundled = ytdlp::bundled_ytdlp_path().map_err(|e| e.to_string())?;
    if !bundled.exists() {
        return Ok(target);
    }
    let needs_copy = if target.exists() {
        match (version_of(&bundled).await, version_of(&target).await) {
            (Some(b), Some(t)) => b > t,
            (_, None) => true, // broken copy
            _ => false,
        }
    } else {
        true
    };
    if needs_copy {
        std::fs::copy(&bundled, &target).map_err(|e| format!("Couldn't copy yt-dlp: {e}"))?;
    }
    Ok(target)
}

/// Runs `yt-dlp -U` on the engine copy.
pub async fn update(app: &AppHandle) -> EngineUpdate {
    let _ = app.emit(EVT_ENGINE, EngineUpdate { state: "checking".into(), version: None, message: None });
    let result = match ytdlp::ytdlp_path() {
        Ok(exe) if ytdlp::is_engine_copy(&exe) => {
            let out = process::command(&exe, &["-U".to_string()]).output().await;
            match out {
                Ok(o) => {
                    let text = format!("{}\n{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
                    let version = version_of(&exe).await;
                    let last = text.lines().map(str::trim).filter(|l| !l.is_empty()).last().unwrap_or("").to_string();
                    let state = if !o.status.success() {
                        "failed"
                    } else if text.contains("Updated yt-dlp to") {
                        "updated"
                    } else {
                        "up_to_date"
                    };
                    EngineUpdate { state: state.into(), version, message: Some(last) }
                }
                Err(e) => EngineUpdate { state: "failed".into(), version: None, message: Some(e.to_string()) },
            }
        }
        Ok(_) => EngineUpdate {
            state: "failed".into(),
            version: None,
            message: Some("The updatable copy of yt-dlp isn't set up yet. Restart the app and try again.".into()),
        },
        Err(e) => EngineUpdate { state: "failed".into(), version: None, message: Some(e.to_string()) },
    };
    let _ = app.emit(EVT_ENGINE, result.clone());
    result
}
