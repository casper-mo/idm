use serde::{Deserialize, Serialize};
use std::path::Path;

/// Prefix on yt-dlp progress lines (JSON follows).
pub const PROGRESS_PREFIX: &str = "IDMP";
/// Prefix on the line that carries the video title.
pub const TITLE_PREFIX: &str = "IDMT";
/// Prefix on the line that carries the final file path.
pub const FILE_PREFIX: &str = "IDMF";
/// Prefix on the line that carries "<video id>|<format id>" (e.g. "abc|137+140").
pub const FORMAT_PREFIX: &str = "IDMK";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Preset {
    BestCompat,
    Max,
    P1080,
    P720,
    P480,
    AudioMp3,
}

impl Preset {
    fn args(self) -> Vec<&'static str> {
        match self {
            Preset::BestCompat => vec![
                "-S",
                "vcodec:h264,res,acodec:m4a",
                "--merge-output-format",
                "mp4",
            ],
            Preset::Max => vec!["-S", "res,fps", "--merge-output-format", "mkv"],
            Preset::P1080 => vec![
                "-S",
                "res:1080,vcodec:h264,acodec:m4a",
                "--merge-output-format",
                "mp4",
            ],
            Preset::P720 => vec![
                "-S",
                "res:720,vcodec:h264,acodec:m4a",
                "--merge-output-format",
                "mp4",
            ],
            Preset::P480 => vec![
                "-S",
                "res:480,vcodec:h264,acodec:m4a",
                "--merge-output-format",
                "mp4",
            ],
            Preset::AudioMp3 => vec!["-x", "--audio-format", "mp3", "--audio-quality", "0"],
        }
    }
}

/// Where yt-dlp gets login cookies from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cookies {
    None,
    /// An imported Netscape-format cookies.txt.
    File(std::path::PathBuf),
    /// Read straight from Firefox's profile (Chrome/Edge block this on Windows).
    Firefox,
}

impl Cookies {
    pub fn args(&self) -> Vec<String> {
        match self {
            Cookies::None => vec![],
            Cookies::File(p) => vec!["--cookies".into(), p.to_string_lossy().into_owned()],
            Cookies::Firefox => vec!["--cookies-from-browser".into(), "firefox".into()],
        }
    }
}

pub struct DownloadRequest<'a> {
    pub url: &'a str,
    pub output_dir: &'a Path,
    pub preset: Preset,
    /// Folder that contains ffmpeg.exe and ffprobe.exe.
    pub ffmpeg_dir: &'a Path,
    /// "07 - " style prefix for playlist items (M3). `None` for single videos.
    pub index_prefix: Option<String>,
    pub cookies: Cookies,
}

/// Builds the full argument list for one download. Passed straight to the
/// process (no shell), so titles and paths with quotes or Arabic text are safe.
pub fn download_args(req: &DownloadRequest) -> Vec<String> {
    // Playlist items are already unique by their number ("07 - Title");
    // single videos keep the id so two same-titled videos can't collide.
    let template = match req.index_prefix.as_deref() {
        Some(prefix) => format!("{prefix}%(title)s.%(ext)s"),
        None => "%(title)s [%(id)s].%(ext)s".to_string(),
    };
    let archive = req.output_dir.join(".idm-archive.txt");

    let mut args: Vec<String> = vec![
        "--no-playlist".into(),
        "--newline".into(),
        "--progress".into(),
        "--no-simulate".into(),
        "--progress-template".into(),
        format!("download:{PROGRESS_PREFIX}%(progress)j"),
        "--print".into(),
        format!("before_dl:{TITLE_PREFIX}%(title)s"),
        "--print".into(),
        format!("before_dl:{FORMAT_PREFIX}%(id)s|%(format_id)s"),
        "--print".into(),
        format!("after_move:{FILE_PREFIX}%(filepath)s"),
        "-P".into(),
        req.output_dir.to_string_lossy().into_owned(),
        "-o".into(),
        template,
        "--download-archive".into(),
        archive.to_string_lossy().into_owned(),
        "--ffmpeg-location".into(),
        req.ffmpeg_dir.to_string_lossy().into_owned(),
        "--windows-filenames".into(),
        "--trim-filenames".into(),
        "160".into(),
        "--no-mtime".into(),
        "--continue".into(),
        "--retries".into(),
        "10".into(),
        "--fragment-retries".into(),
        "10".into(),
        "--encoding".into(),
        "utf-8".into(),
    ];
    args.extend(req.cookies.args());
    args.extend(req.preset.args().into_iter().map(String::from));
    // `--` stops option parsing, so a URL can never be read as a flag.
    args.push("--".into());
    args.push(req.url.to_string());
    args
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn url_is_last_after_double_dash() {
        let out = PathBuf::from("/tmp/out");
        let bin = PathBuf::from("/tmp/bin");
        let args = download_args(&DownloadRequest {
            url: "https://youtu.be/abc",
            output_dir: &out,
            preset: Preset::AudioMp3,
            ffmpeg_dir: &bin,
            index_prefix: Some("07 - ".into()),
            cookies: Cookies::File(PathBuf::from("/c/instagram.txt")),
        });
        assert_eq!(args.last().unwrap(), "https://youtu.be/abc");
        assert_eq!(args[args.len() - 2], "--");
        assert!(args.contains(&"07 - %(title)s.%(ext)s".to_string()));
        assert!(args.contains(&"mp3".to_string()));
        let i = args.iter().position(|a| a == "--cookies").unwrap();
        assert_eq!(args[i + 1], "/c/instagram.txt");
    }

    #[test]
    fn preset_serde_names() {
        let p: Preset = serde_json::from_str("\"p1080\"").unwrap();
        assert_eq!(p, Preset::P1080);
        let p: Preset = serde_json::from_str("\"best_compat\"").unwrap();
        assert_eq!(p, Preset::BestCompat);
    }
}
