//! Everything that knows how to talk to yt-dlp: where the binaries live,
//! which arguments to pass, and how to read its output.

pub mod args;
pub mod errors;
pub mod probe;
pub mod process;
pub mod progress;
pub mod subs;

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// `%LOCALAPPDATA%\com.caspermo.idm\bin`, set once at startup (see engine.rs).
static ENGINE_DIR: OnceLock<PathBuf> = OnceLock::new();

pub fn set_engine_dir(dir: PathBuf) {
    let _ = ENGINE_DIR.set(dir);
}

/// Folder that holds the sidecars (yt-dlp, ffmpeg, ffprobe).
///
/// Tauri copies `externalBin` entries next to the app executable, with the
/// target triple stripped from the name. This is true both for `tauri dev`
/// (`src-tauri/target/debug/`) and for the installed app.
///
/// ffmpeg and ffprobe always run from here; yt-dlp runs from the updatable
/// copy in the engine folder when it exists (see `ytdlp_path`).
pub fn bin_dir() -> std::io::Result<PathBuf> {
    let exe = std::env::current_exe()?;
    Ok(exe
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from(".")))
}

pub fn exe_name(name: &str) -> String {
    if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    }
}

/// The yt-dlp shipped next to the app (seed for the updatable copy).
pub fn bundled_ytdlp_path() -> std::io::Result<PathBuf> {
    Ok(bin_dir()?.join(exe_name("yt-dlp")))
}

/// The yt-dlp to run: the self-updating copy if present, else the bundled one.
pub fn ytdlp_path() -> std::io::Result<PathBuf> {
    if let Some(dir) = ENGINE_DIR.get() {
        let copy = dir.join(exe_name("yt-dlp"));
        if copy.is_file() {
            return Ok(copy);
        }
    }
    bundled_ytdlp_path()
}

pub fn is_engine_copy(path: &Path) -> bool {
    ENGINE_DIR.get().is_some_and(|d| path.starts_with(d))
}

pub fn ffmpeg_path() -> std::io::Result<PathBuf> {
    Ok(bin_dir()?.join(exe_name("ffmpeg")))
}
