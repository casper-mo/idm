use super::args::{FILE_PREFIX, FORMAT_PREFIX, PROGRESS_PREFIX, TITLE_PREFIX};
use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    /// 0.0 ..= 1.0, or `None` when yt-dlp doesn't know the total size.
    pub fraction: Option<f64>,
    pub downloaded_bytes: Option<u64>,
    pub total_bytes: Option<u64>,
    pub speed_bps: Option<f64>,
    pub eta_s: Option<u64>,
    /// yt-dlp reported `"status": "finished"` for the current file.
    #[serde(skip)]
    pub finished: bool,
    /// The `.part` file being written, for cleanup on cancel.
    #[serde(skip)]
    pub tmp_file: Option<String>,
}

#[derive(Debug, PartialEq)]
pub enum Line {
    Progress(Progress),
    Title(String),
    /// Video id and how many files will be downloaded (2 for video+audio).
    Formats { video_id: String, parts: u32 },
    FinalPath(String),
    /// ffmpeg is merging video+audio, or converting audio.
    PostProcessing,
    Other,
}

fn num(v: &Value, key: &str) -> Option<f64> {
    v.get(key).and_then(Value::as_f64).filter(|n| n.is_finite())
}

pub fn parse_line(raw: &str) -> Line {
    let line = raw.trim();

    if let Some(json) = line.strip_prefix(PROGRESS_PREFIX) {
        let Ok(v) = serde_json::from_str::<Value>(json) else {
            return Line::Other;
        };
        let downloaded = num(&v, "downloaded_bytes");
        let total = num(&v, "total_bytes").or_else(|| num(&v, "total_bytes_estimate"));
        let finished = v.get("status").and_then(Value::as_str) == Some("finished");
        let fraction = match (downloaded, total) {
            _ if finished => Some(1.0),
            (Some(d), Some(t)) if t > 0.0 => Some((d / t).clamp(0.0, 1.0)),
            _ => None,
        };
        return Line::Progress(Progress {
            fraction,
            downloaded_bytes: downloaded.map(|n| n as u64),
            total_bytes: total.map(|n| n as u64),
            speed_bps: num(&v, "speed"),
            eta_s: num(&v, "eta").map(|n| n as u64),
            finished,
            tmp_file: v.get("tmpfilename").and_then(Value::as_str).map(String::from),
        });
    }
    if let Some(title) = line.strip_prefix(TITLE_PREFIX) {
        return Line::Title(title.to_string());
    }
    if let Some(rest) = line.strip_prefix(FORMAT_PREFIX) {
        let (id, fmt) = rest.split_once('|').unwrap_or((rest, ""));
        let parts = fmt.matches('+').count() as u32 + 1;
        return Line::Formats { video_id: id.to_string(), parts };
    }
    if let Some(path) = line.strip_prefix(FILE_PREFIX) {
        return Line::FinalPath(path.to_string());
    }
    if line.starts_with("[Merger]")
        || line.starts_with("[ExtractAudio]")
        || line.starts_with("[VideoConvertor]")
    {
        return Line::PostProcessing;
    }
    Line::Other
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_progress_json() {
        let l = r#"IDMP{"status": "downloading", "downloaded_bytes": 5000, "total_bytes": 10000, "speed": 2500.5, "eta": 2, "tmpfilename": "x.part"}"#;
        match parse_line(l) {
            Line::Progress(p) => {
                assert_eq!(p.fraction, Some(0.5));
                assert_eq!(p.total_bytes, Some(10000));
                assert_eq!(p.eta_s, Some(2));
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn uses_estimate_and_handles_nulls() {
        let l = r#"IDMP{"status": "downloading", "downloaded_bytes": 100, "total_bytes": null, "total_bytes_estimate": 400.0, "speed": null, "eta": null}"#;
        let Line::Progress(p) = parse_line(l) else { panic!() };
        assert_eq!(p.fraction, Some(0.25));
        assert_eq!(p.speed_bps, None);
    }

    #[test]
    fn formats_line_counts_parts() {
        assert_eq!(parse_line("IDMKabc|137+140"), Line::Formats { video_id: "abc".into(), parts: 2 });
        assert_eq!(parse_line("IDMKxyz|18"), Line::Formats { video_id: "xyz".into(), parts: 1 });
    }

    #[test]
    fn finished_status_is_full() {
        let Line::Progress(p) = parse_line(r#"IDMP{"status": "finished", "downloaded_bytes": 10, "total_bytes": null}"#) else { panic!() };
        assert!(p.finished);
        assert_eq!(p.fraction, Some(1.0));
    }

    #[test]
    fn title_path_and_merger() {
        assert_eq!(parse_line("IDMTدرس 1\r"), Line::Title("درس 1".into()));
        assert_eq!(
            parse_line(r"IDMFD:\Videos\a [x].mp4"),
            Line::FinalPath(r"D:\Videos\a [x].mp4".into())
        );
        assert_eq!(
            parse_line("[Merger] Merging formats into \"a.mp4\""),
            Line::PostProcessing
        );
        assert_eq!(parse_line("[youtube] abc: Downloading webpage"), Line::Other);
    }
}
