//! Everything that knows how to talk to yt-dlp: where the binaries live,
//! which arguments to pass, and how to read its output.

pub mod args;
pub mod errors;
pub mod probe;
pub mod process;
pub mod progress;

use std::path::PathBuf;

/// Folder that holds the sidecars (yt-dlp, ffmpeg, ffprobe).
///
/// Tauri copies `externalBin` entries next to the app executable, with the
/// target triple stripped from the name. This is true both for `tauri dev`
/// (`src-tauri/target/debug/`) and for the installed app.
///
/// M6 will switch yt-dlp to a self-updating copy in `%LOCALAPPDATA%\IDM\bin`.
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

pub fn ytdlp_path() -> std::io::Result<PathBuf> {
    Ok(bin_dir()?.join(exe_name("yt-dlp")))
}

pub fn ffmpeg_path() -> std::io::Result<PathBuf> {
    Ok(bin_dir()?.join(exe_name("ffmpeg")))
}
