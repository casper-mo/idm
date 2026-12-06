//! Reads a link's metadata before downloading: one video, or a playlist's
//! entries (via `--flat-playlist -J`, which is fast because it doesn't
//! resolve formats).

use serde::Serialize;
use serde_json::Value;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub const ARCHIVE_FILE: &str = ".idm-archive.txt";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProbeEntry {
    pub url: String,
    pub video_id: Option<String>,
    pub title: Option<String>,
    pub duration_s: Option<i64>,
    pub thumbnail_url: Option<String>,
    pub playlist_index: Option<i64>,
    pub already_downloaded: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProbeResult {
    pub platform: String,
    pub kind: String, // "single" | "playlist"
    pub title: Option<String>,
    pub entries: Vec<ProbeEntry>,
    /// Where the files will go (playlist subfolder included).
    pub target_dir: String,
}

/// `no_playlist`: read only the video of a `watch?v=…&list=…` link.
pub fn probe_args(url: &str, cookies: &super::args::Cookies, no_playlist: bool) -> Vec<String> {
    let mut args: Vec<String> = ["--flat-playlist", "-J", "--no-warnings", "--encoding", "utf-8"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    if no_playlist {
        args.push("--no-playlist".into());
    }
    args.extend(cookies.args());
    args.push("--".into());
    args.push(url.to_string());
    args
}

/// youtube | facebook | instagram | tiktok | other, from the link's host.
pub fn detect_platform(url: &str) -> &'static str {
    let host = url
        .split("://")
        .nth(1)
        .unwrap_or(url)
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
        .to_lowercase();
    let is = |d: &str| host == d || host.ends_with(&format!(".{d}"));
    if is("youtube.com") || is("youtu.be") || is("youtube-nocookie.com") {
        "youtube"
    } else if is("facebook.com") || is("fb.watch") || is("fb.com") {
        "facebook"
    } else if is("instagram.com") {
        "instagram"
    } else if is("tiktok.com") {
        "tiktok"
    } else {
        "other"
    }
}

/// Makes a playlist title safe as a Windows folder name.
pub fn safe_folder_name(title: &str) -> String {
    const RESERVED: [&str; 22] = [
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9",
        "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ];
    let cleaned: String = title
        .chars()
        .map(|c| if "<>:\"/\\|?*".contains(c) || c.is_control() { ' ' } else { c })
        .collect();
    let mut name = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    name = name.chars().take(80).collect();
    let name = name.trim_end_matches(['.', ' ']).to_string();
    if name.is_empty() || RESERVED.contains(&name.to_uppercase().as_str()) {
        format!("Playlist {name}").trim().to_string()
    } else {
        name
    }
}

/// Folder a batch downloads into: playlists get their own subfolder.
pub fn target_dir(base: &Path, kind: &str, title: Option<&str>) -> PathBuf {
    match (kind, title) {
        ("playlist", Some(t)) => base.join(safe_folder_name(t)),
        ("playlist", None) => base.join("Playlist"),
        _ => base.to_path_buf(),
    }
}

/// Zero-padding for "07 - Title": at least 2 digits, more for big playlists.
pub fn index_width(count: usize) -> i64 {
    (count.max(1).to_string().len() as i64).max(2)
}

/// "youtube abc123" lines yt-dlp wrote to the archive in that folder.
pub fn read_archive(dir: &Path) -> HashSet<String> {
    std::fs::read_to_string(dir.join(ARCHIVE_FILE))
        .map(|s| s.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect())
        .unwrap_or_default()
}

fn str_of(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).filter(|s| !s.is_empty()).map(String::from)
}

fn pick_thumbnail(v: &Value) -> Option<String> {
    if let Some(t) = str_of(v, "thumbnail") {
        return Some(t);
    }
    let thumbs = v.get("thumbnails")?.as_array()?;
    // Smallest one that is at least 160 px wide, else the first.
    thumbs
        .iter()
        .filter(|t| t.get("width").and_then(Value::as_i64).unwrap_or(0) >= 160)
        .min_by_key(|t| t.get("width").and_then(Value::as_i64).unwrap_or(i64::MAX))
        .or_else(|| thumbs.first())
        .and_then(|t| str_of(t, "url"))
}

fn entry_url(v: &Value) -> Option<String> {
    let url = str_of(v, "webpage_url").or_else(|| str_of(v, "url"))?;
    if url.starts_with("http") {
        return Some(url);
    }
    // Some extractors give a bare id in `url`.
    match str_of(v, "ie_key").as_deref() {
        Some("Youtube") => Some(format!("https://www.youtube.com/watch?v={url}")),
        _ => None,
    }
}

fn archive_key(v: &Value, fallback_extractor: Option<&str>) -> Option<String> {
    let extractor = str_of(v, "extractor_key")
        .or_else(|| str_of(v, "ie_key"))
        .or_else(|| fallback_extractor.map(String::from))?;
    let id = str_of(v, "id")?;
    // Same format yt-dlp writes: lowercase extractor, id as-is (ids are case-sensitive).
    Some(format!("{} {}", extractor.to_lowercase(), id))
}

/// Turns yt-dlp's `-J` output into a preview, marking entries already in
/// the target folder's archive.
pub fn parse_probe(json: &Value, source_url: &str, base_dir: &Path) -> ProbeResult {
    let platform = detect_platform(source_url).to_string();
    let is_playlist = json.get("_type").and_then(Value::as_str) == Some("playlist");
    let title = str_of(json, "title");
    let kind = if is_playlist { "playlist" } else { "single" };
    let dir = target_dir(base_dir, kind, title.as_deref());
    let archive = read_archive(&dir);
    let parent_extractor = str_of(json, "extractor_key");

    let make = |v: &Value, index: Option<i64>| -> Option<ProbeEntry> {
        let url = entry_url(v).or_else(|| (!is_playlist).then(|| source_url.to_string()))?;
        let key = archive_key(v, parent_extractor.as_deref());
        Some(ProbeEntry {
            url,
            video_id: str_of(v, "id"),
            title: str_of(v, "title"),
            duration_s: v.get("duration").and_then(Value::as_f64).map(|d| d.round() as i64),
            thumbnail_url: pick_thumbnail(v),
            playlist_index: index,
            already_downloaded: key.is_some_and(|k| archive.contains(&k)),
        })
    };

    let entries = if is_playlist {
        json.get("entries")
            .and_then(Value::as_array)
            .map(|list| {
                list.iter()
                    .enumerate()
                    .filter(|(_, v)| !v.is_null())
                    .filter_map(|(i, v)| make(v, Some(i as i64 + 1)))
                    .collect()
            })
            .unwrap_or_default()
    } else {
        make(json, None).into_iter().collect()
    };

    ProbeResult { platform, kind: kind.into(), title, entries, target_dir: dir.to_string_lossy().into_owned() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn platforms() {
        assert_eq!(detect_platform("https://www.youtube.com/watch?v=x"), "youtube");
        assert_eq!(detect_platform("https://youtu.be/x"), "youtube");
        assert_eq!(detect_platform("https://m.facebook.com/watch/?v=1"), "facebook");
        assert_eq!(detect_platform("https://fb.watch/abc"), "facebook");
        assert_eq!(detect_platform("https://www.instagram.com/reel/x/"), "instagram");
        assert_eq!(detect_platform("https://vm.tiktok.com/x"), "tiktok");
        assert_eq!(detect_platform("https://notyoutube.com/x"), "other");
    }

    #[test]
    fn folder_names() {
        assert_eq!(safe_folder_name("React: Hooks / Part 1?"), "React Hooks Part 1");
        assert_eq!(safe_folder_name("dots..."), "dots");
        assert_eq!(safe_folder_name("con"), "Playlist con");
        assert_eq!(safe_folder_name("دورة رياكت"), "دورة رياكت");
        assert_eq!(index_width(9), 2);
        assert_eq!(index_width(150), 3);
    }

    #[test]
    fn parses_flat_playlist_and_archive() {
        let dir = std::env::temp_dir().join(format!("idm-probe-{}", std::process::id()));
        let target = dir.join("My List");
        std::fs::create_dir_all(&target).unwrap();
        std::fs::write(target.join(ARCHIVE_FILE), "youtube bbb\n").unwrap();

        let j = json!({
            "_type": "playlist", "title": "My List", "extractor_key": "YoutubeTab",
            "entries": [
                {"_type": "url", "ie_key": "Youtube", "id": "aaa", "url": "https://www.youtube.com/watch?v=aaa",
                 "title": "One", "duration": 61.4,
                 "thumbnails": [{"url": "https://i/a_s.jpg", "width": 120}, {"url": "https://i/a_m.jpg", "width": 168}, {"url": "https://i/a_l.jpg", "width": 336}]},
                {"_type": "url", "ie_key": "Youtube", "id": "bbb", "url": "https://www.youtube.com/watch?v=bbb", "title": "Two"},
                null
            ]
        });
        let r = parse_probe(&j, "https://www.youtube.com/playlist?list=PL1", &dir);
        assert_eq!(r.kind, "playlist");
        assert_eq!(r.entries.len(), 2);
        assert_eq!(r.entries[0].duration_s, Some(61));
        assert_eq!(r.entries[0].thumbnail_url.as_deref(), Some("https://i/a_m.jpg"));
        assert_eq!(r.entries[1].playlist_index, Some(2));
        assert!(!r.entries[0].already_downloaded);
        assert!(r.entries[1].already_downloaded);
        assert!(r.target_dir.ends_with("My List"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parses_single_video() {
        let j = json!({"id": "xyz", "title": "Clip", "extractor_key": "TikTok", "webpage_url": "https://www.tiktok.com/@a/video/1", "thumbnail": "https://t/1.jpg", "duration": 15});
        let r = parse_probe(&j, "https://vm.tiktok.com/abc", Path::new("/tmp"));
        assert_eq!(r.kind, "single");
        assert_eq!(r.platform, "tiktok");
        assert_eq!(r.entries.len(), 1);
        assert_eq!(r.entries[0].url, "https://www.tiktok.com/@a/video/1");
        assert_eq!(r.entries[0].playlist_index, None);
    }
}
