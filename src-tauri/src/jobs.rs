//! Runs one yt-dlp process and streams its state to the UI as events.
//! M2 replaces the fire-and-forget spawn with a scheduler + SQLite queue.

use crate::ytdlp::errors::{self, ErrorCode};
use crate::ytdlp::progress::{parse_line, Line, Progress};
use serde::Serialize;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};

pub const EVT_PROGRESS: &str = "job:progress";
pub const EVT_STATUS: &str = "job:status";

/// Max progress events per job per second is 1 / this.
const PROGRESS_EVERY: Duration = Duration::from_millis(250);

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum JobStatus {
    Downloading,
    Merging,
    Done,
    Failed,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgressEvent {
    pub id: String,
    #[serde(flatten)]
    pub progress: Progress,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusEvent {
    pub id: String,
    pub status: JobStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_code: Option<ErrorCode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_detail: Option<String>,
}

impl StatusEvent {
    fn new(id: &str, status: JobStatus) -> Self {
        Self { id: id.into(), status, title: None, file_path: None, error_code: None, error_detail: None }
    }
}

fn emit_status(app: &AppHandle, ev: StatusEvent) {
    let _ = app.emit(EVT_STATUS, ev);
}

fn fail(app: &AppHandle, id: &str, code: ErrorCode, detail: String) {
    let mut ev = StatusEvent::new(id, JobStatus::Failed);
    ev.error_code = Some(code);
    ev.error_detail = Some(detail);
    emit_status(app, ev);
}

/// Reads a stream line by line, tolerating invalid UTF-8 and `\r` separators.
async fn for_each_line<R, F>(reader: R, mut f: F)
where
    R: AsyncRead + Unpin,
    F: FnMut(&str),
{
    let mut reader = BufReader::new(reader);
    let mut buf = Vec::with_capacity(512);
    loop {
        buf.clear();
        match reader.read_until(b'\n', &mut buf).await {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                let text = String::from_utf8_lossy(&buf);
                for part in text.split('\r').map(str::trim).filter(|s| !s.is_empty()) {
                    f(part);
                }
            }
        }
    }
}

pub fn build_command(exe: &PathBuf, args: &[String]) -> tokio::process::Command {
    let mut cmd = tokio::process::Command::new(exe);
    cmd.args(args)
        .env("PYTHONIOENCODING", "utf-8")
        .env("PYTHONUTF8", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    {
        // CREATE_NO_WINDOW: don't flash a console window for each download.
        cmd.creation_flags(0x0800_0000);
    }
    cmd
}

pub async fn run(app: AppHandle, id: String, exe: PathBuf, args: Vec<String>) {
    emit_status(&app, StatusEvent::new(&id, JobStatus::Downloading));

    let mut child = match build_command(&exe, &args).spawn() {
        Ok(c) => c,
        Err(e) => return fail(&app, &id, ErrorCode::Unknown, format!("Could not start yt-dlp: {e}")),
    };
    let stdout = child.stdout.take().expect("stdout is piped");
    let stderr = child.stderr.take().expect("stderr is piped");

    // Collect stderr in the background; keep only the tail.
    let err_task = tauri::async_runtime::spawn(async move {
        let mut tail: Vec<String> = Vec::new();
        for_each_line(stderr, |l| {
            tail.push(l.to_string());
            if tail.len() > 60 {
                tail.remove(0);
            }
        })
        .await;
        tail.join("\n")
    });

    let mut final_path: Option<String> = None;
    let mut last_emit = Instant::now() - PROGRESS_EVERY;
    {
        let app = app.clone();
        let id = id.clone();
        let final_path = &mut final_path;
        let mut merging = false;
        for_each_line(stdout, move |line| match parse_line(line) {
            Line::Progress(progress) => {
                let done = progress.fraction == Some(1.0);
                if done || last_emit.elapsed() >= PROGRESS_EVERY {
                    last_emit = Instant::now();
                    let _ = app.emit(EVT_PROGRESS, ProgressEvent { id: id.clone(), progress });
                }
            }
            Line::Title(title) => {
                let mut ev = StatusEvent::new(&id, JobStatus::Downloading);
                ev.title = Some(title);
                emit_status(&app, ev);
            }
            Line::PostProcessing if !merging => {
                merging = true;
                emit_status(&app, StatusEvent::new(&id, JobStatus::Merging));
            }
            Line::FinalPath(p) => *final_path = Some(p),
            _ => {}
        })
        .await;
    }

    let status = child.wait().await;
    let stderr_text = err_task.await.unwrap_or_default();

    match status {
        Ok(s) if s.success() => {
            let mut ev = StatusEvent::new(&id, JobStatus::Done);
            ev.file_path = final_path;
            emit_status(&app, ev);
        }
        Ok(_) => fail(&app, &id, errors::classify(&stderr_text), errors::summary(&stderr_text)),
        Err(e) => fail(&app, &id, ErrorCode::Unknown, e.to_string()),
    }
}
