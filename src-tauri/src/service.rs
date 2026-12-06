//! The work behind the "read link" and "add to queue" commands, kept apart
//! from `#[tauri::command]` so integration tests can call it directly.

use crate::cookies;
use crate::db::{self, NewBatch};
use crate::model::NewJob;
use crate::scheduler::Scheduler;
use crate::ytdlp::{
    self,
    args::Preset,
    errors::{self, ErrorCode},
    probe::{self, ProbeResult},
    process,
};
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tauri::Runtime;

/// How long reading a link may take (big playlists are slow).
const PROBE_TIMEOUT: Duration = Duration::from_secs(180);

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
    /// The CC key; None = use the default from Settings.
    #[serde(default)]
    pub subtitles: Option<bool>,
    pub entries: Vec<NewJob>,
}

fn check_url(url: &str) -> Result<(), String> {
    if url.starts_with("http://") || url.starts_with("https://") {
        Ok(())
    } else {
        Err("Please paste a full link that starts with https://".into())
    }
}

/// A YouTube watch link that also names a playlist (`watch?v=…&list=…`).
fn is_video_in_playlist(url: &str) -> bool {
    probe::detect_platform(url) == "youtube"
        && url.contains("list=")
        && (url.contains("?v=") || url.contains("&v=") || url.contains("youtu.be/"))
}

async fn run_probe(exe: &Path, args: &[String]) -> Result<serde_json::Value, String> {
    let out = tokio::time::timeout(PROBE_TIMEOUT, process::command(exe, args).output())
        .await
        .map_err(|_| "Timed out reading the link. Check your connection and try again.".to_string())?
        .map_err(|e| format!("Could not start yt-dlp: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let hint = match errors::classify(&stderr) {
            ErrorCode::LoginRequired => "\n\nThis link needs a login: import cookies for this site in Settings → Accounts.",
            ErrorCode::ExtractorOutdated => "\n\nThe site may have changed: try updating the download engine in Settings.",
            _ => "",
        };
        return Err(format!("{}{hint}", errors::summary(&stderr)));
    }
    serde_json::from_slice(&out.stdout).map_err(|e| format!("Unexpected yt-dlp output: {e}"))
}

/// Reads a link's title and entries for the preview checklist.
///
/// A `watch?v=…&list=…` link is read as the playlist; if the playlist can't be
/// read (private, deleted, or a broken `list=` id) it falls back to just the
/// video instead of failing.
pub async fn probe_link<R: Runtime>(sched: &Scheduler<R>, url: &str, output_dir: &str) -> Result<ProbeResult, String> {
    let url = url.trim();
    check_url(url)?;
    let exe = ytdlp::ytdlp_path().map_err(|e| e.to_string())?;
    let cookie_src = cookies::for_platform(&sched.db(), probe::detect_platform(url));

    let json = match run_probe(&exe, &probe::probe_args(url, &cookie_src, false)).await {
        Ok(j) => j,
        Err(e) if is_video_in_playlist(url) => run_probe(&exe, &probe::probe_args(url, &cookie_src, true))
            .await
            .map_err(|_| e)?,
        Err(e) => return Err(e),
    };
    let result = probe::parse_probe(&json, url, Path::new(output_dir));
    if result.entries.is_empty() {
        return Err("No videos found at this link.".into());
    }
    Ok(result)
}

/// Saves a batch and its jobs, then wakes the scheduler.
pub fn add_batch<R: Runtime>(sched: &Scheduler<R>, req: &AddBatchRequest) -> Result<Vec<String>, String> {
    let url = req.source_url.trim();
    check_url(url)?;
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
        subtitles: req.preset != Preset::AudioMp3 && req.subtitles.unwrap_or_else(|| sched.settings().subtitles),
    };
    let (_, ids) = db::insert_batch(&mut sched.db(), &batch, &req.entries).map_err(|e| e.to_string())?;
    for id in &ids {
        sched.emit_job(id);
    }
    sched.wake();
    Ok(ids)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_video_in_playlist_links() {
        assert!(is_video_in_playlist("https://www.youtube.com/watch?v=ti-27-kPuV8&list=PLSDQgpYHlexE&index=10"));
        assert!(is_video_in_playlist("https://youtu.be/abc?list=PL1"));
        assert!(!is_video_in_playlist("https://www.youtube.com/playlist?list=PL1"));
        assert!(!is_video_in_playlist("https://www.youtube.com/watch?v=abc"));
    }
}
