//! Imported cookies.txt files, one per platform, kept in the app data folder.

use crate::db;
use crate::ytdlp::args::Cookies;
use rusqlite::Connection;
use std::path::{Path, PathBuf};

pub const PLATFORMS: [&str; 4] = ["youtube", "facebook", "instagram", "tiktok"];

/// Platforms where reading Firefox's cookies is offered.
const FIREFOX_PLATFORMS: [&str; 3] = ["facebook", "instagram", "tiktok"];

/// Cookies to use for a link on `platform`: an imported file wins, then
/// Firefox (if enabled), else none.
///
/// Takes the already-locked connection and reads settings through it, so
/// callers lock the database exactly once (locking it twice in one
/// expression deadlocked the app).
pub fn for_platform(conn: &Connection, platform: &str) -> Cookies {
    if let Some(p) = db::cookie_path(conn, platform).map(PathBuf::from).filter(|p| p.is_file()) {
        return Cookies::File(p);
    }
    if db::load_settings(conn).firefox_cookies && FIREFOX_PLATFORMS.contains(&platform) {
        return Cookies::Firefox;
    }
    Cookies::None
}

/// Rough check that a file is a Netscape-format cookies.txt.
pub fn looks_like_cookies_txt(text: &str) -> bool {
    let header = text.lines().next().unwrap_or("").to_lowercase();
    if header.contains("netscape http cookie file") || header.contains("http cookie file") {
        return true;
    }
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .any(|l| l.split('\t').count() >= 7)
}

/// Copies the user's file into `<data>/cookies/<platform>.txt`.
pub fn import(data_dir: &Path, platform: &str, source: &Path) -> Result<PathBuf, String> {
    if !PLATFORMS.contains(&platform) {
        return Err(format!("Unknown platform: {platform}"));
    }
    let text = std::fs::read_to_string(source).map_err(|e| format!("Can't read the file: {e}"))?;
    if !looks_like_cookies_txt(&text) {
        return Err("This doesn't look like a cookies.txt file (Netscape format). Export it with a \"Get cookies.txt\" browser extension.".into());
    }
    let dir = data_dir.join("cookies");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let dest = dir.join(format!("{platform}.txt"));
    std::fs::write(&dest, text).map_err(|e| e.to_string())?;
    Ok(dest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_cookie_files() {
        assert!(looks_like_cookies_txt("# Netscape HTTP Cookie File\n.instagram.com\tTRUE\t/\tTRUE\t0\tsessionid\tx"));
        assert!(looks_like_cookies_txt(".tiktok.com\tTRUE\t/\tTRUE\t0\tsid\tabc\n"));
        assert!(!looks_like_cookies_txt("{\"json\": true}"));
    }
}
