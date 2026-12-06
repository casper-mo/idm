use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    LoginRequired,
    Unavailable,
    ExtractorOutdated,
    Network,
    Disk,
    Unknown,
}

/// Maps yt-dlp's stderr text to an error code the UI can explain.
pub fn classify(stderr: &str) -> ErrorCode {
    let s = stderr.to_lowercase();
    let has = |needles: &[&str]| needles.iter().any(|n| s.contains(n));

    if has(&["sign in to confirm", "login required", "use --cookies", "cookies-from-browser", "requires authentication"]) {
        ErrorCode::LoginRequired
    } else if has(&["video unavailable", "private video", "has been removed", "not available"]) {
        ErrorCode::Unavailable
    } else if has(&["no space left", "permission denied", "access is denied"]) {
        ErrorCode::Disk
    } else if has(&["timed out", "connection reset", "getaddrinfo failed", "network is unreachable", "temporary failure in name resolution"]) {
        ErrorCode::Network
    } else if has(&["unsupported url", "unable to extract", "http error 403", "nsig extraction failed"]) {
        ErrorCode::ExtractorOutdated
    } else {
        ErrorCode::Unknown
    }
}

/// The last `ERROR:` line, or the last non-empty line, for showing to the user.
pub fn summary(stderr: &str) -> String {
    let lines: Vec<&str> = stderr.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    lines
        .iter()
        .rev()
        .find(|l| l.starts_with("ERROR:"))
        .or_else(|| lines.last())
        .map(|l| l.trim_start_matches("ERROR:").trim().to_string())
        .unwrap_or_else(|| "yt-dlp exited with an error".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies() {
        assert_eq!(classify("ERROR: [instagram] x: Requested content is not available, rate-limit reached or login required. Use --cookies"), ErrorCode::LoginRequired);
        assert_eq!(classify("ERROR: [youtube] abc: Video unavailable"), ErrorCode::Unavailable);
        assert_eq!(classify("ERROR: Unsupported URL: https://x"), ErrorCode::ExtractorOutdated);
        assert_eq!(classify("something odd"), ErrorCode::Unknown);
    }

    #[test]
    fn summary_prefers_error_line() {
        let s = "WARNING: foo\nERROR: [youtube] abc: Video unavailable\n";
        assert_eq!(summary(s), "[youtube] abc: Video unavailable");
    }
}
