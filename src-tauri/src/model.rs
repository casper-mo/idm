//! Types shared by the database, the scheduler and the UI (serialized as camelCase).

use crate::ytdlp::args::Preset;
use crate::ytdlp::errors::ErrorCode;
use crate::ytdlp::subs::SubtitleFile;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Queued,
    Downloading,
    Merging,
    Done,
    Failed,
    Paused,
    Canceled,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Queued => "queued",
            Status::Downloading => "downloading",
            Status::Merging => "merging",
            Status::Done => "done",
            Status::Failed => "failed",
            Status::Paused => "paused",
            Status::Canceled => "canceled",
        }
    }

    pub fn parse(s: &str) -> Status {
        match s {
            "queued" => Status::Queued,
            "downloading" => Status::Downloading,
            "merging" => Status::Merging,
            "done" => Status::Done,
            "failed" => Status::Failed,
            "paused" => Status::Paused,
            _ => Status::Canceled,
        }
    }
}

impl Preset {
    pub fn as_str(self) -> &'static str {
        match self {
            Preset::BestCompat => "best_compat",
            Preset::Max => "max",
            Preset::P1080 => "p1080",
            Preset::P720 => "p720",
            Preset::P480 => "p480",
            Preset::AudioMp3 => "audio_mp3",
        }
    }

    pub fn parse(s: &str) -> Preset {
        serde_json::from_value(serde_json::Value::String(s.into())).unwrap_or(Preset::BestCompat)
    }
}

impl ErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            ErrorCode::LoginRequired => "login_required",
            ErrorCode::Unavailable => "unavailable",
            ErrorCode::ExtractorOutdated => "extractor_outdated",
            ErrorCode::Network => "network",
            ErrorCode::Disk => "disk",
            ErrorCode::Unknown => "unknown",
        }
    }
}

/// One video to download. `output_dir` and `batch_title` come from its batch.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    pub id: String,
    pub batch_id: String,
    pub batch_title: Option<String>,
    pub batch_kind: String,
    pub platform: String,
    pub url: String,
    pub video_id: Option<String>,
    pub title: Option<String>,
    pub playlist_index: Option<i64>,
    pub index_width: i64,
    pub duration_s: Option<i64>,
    pub thumbnail_url: Option<String>,
    pub preset: Preset,
    pub status: Status,
    pub progress: f64,
    pub bytes_total: Option<i64>,
    pub file_path: Option<String>,
    pub error_code: Option<String>,
    pub error_detail: Option<String>,
    pub attempts: i64,
    pub position: i64,
    pub output_dir: String,
    pub created_at: i64,
    pub finished_at: Option<i64>,
    /// Subtitles were requested for this download.
    pub subtitles: bool,
    /// None = not fetched (yet); Some(empty) = none available.
    pub subtitle_files: Option<Vec<SubtitleFile>>,
    pub subtitle_error: Option<String>,
}

/// One entry to enqueue (a single video, or one ticked playlist item).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewJob {
    pub url: String,
    pub video_id: Option<String>,
    pub title: Option<String>,
    pub playlist_index: Option<i64>,
    pub duration_s: Option<i64>,
    pub thumbnail_url: Option<String>,
}

fn default_preset() -> Preset {
    Preset::BestCompat
}
fn default_concurrency() -> u32 {
    3
}
fn default_true() -> bool {
    true
}
fn default_sub_langs() -> Vec<String> {
    vec!["ar".into(), "en".into()]
}
fn default_language() -> String {
    "en".into()
}

/// App settings, stored as one JSON value. Every field has a default so older
/// saved settings keep loading when new fields are added.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    #[serde(default)]
    pub output_dir: Option<String>,
    #[serde(default = "default_preset")]
    pub default_preset: Preset,
    #[serde(default = "default_concurrency")]
    pub max_concurrent: u32,
    #[serde(default = "default_language")]
    pub language: String,
    #[serde(default = "default_true")]
    pub notifications: bool,
    #[serde(default = "default_true")]
    pub clipboard_watch: bool,
    #[serde(default)]
    pub minimize_to_tray: bool,
    #[serde(default = "default_true")]
    pub auto_update_engine: bool,
    #[serde(default)]
    pub firefox_cookies: bool,
    /// Download subtitles by default (the CC key can override per download).
    #[serde(default = "default_true")]
    pub subtitles: bool,
    /// Wanted subtitle languages, in priority order.
    #[serde(default = "default_sub_langs")]
    pub subtitle_langs: Vec<String>,
    /// Also put the subtitles inside the video file.
    #[serde(default)]
    pub embed_subtitles: bool,
    /// When yt-dlp was last checked for updates (ms since epoch).
    #[serde(default)]
    pub engine_last_check: Option<i64>,
}

impl Default for Settings {
    fn default() -> Self {
        serde_json::from_str("{}").expect("all fields have defaults")
    }
}

impl Settings {
    pub fn concurrency(&self) -> usize {
        self.max_concurrent.clamp(1, 5) as usize
    }
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}
