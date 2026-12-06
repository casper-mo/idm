//! The download queue. Rust owns it: the scheduler picks queued jobs up to the
//! concurrency limit, runs one yt-dlp process per job, writes every state
//! change to SQLite and tells the UI through events. React only mirrors it.
//!
//! Locking rules (a broken one froze the app):
//! - never lock `db` twice in one expression (`self.db()` + `self.settings()`)
//! - lock order is `running` → `backoff` → `db`, never the reverse
//! - never talk to the window (focus, notifications) while holding a lock:
//!   that waits for the UI thread, which may be waiting for the same lock

use crate::model::{Job, Settings, Status};
use crate::{cookies, db, notify};
use crate::ytdlp::{
    self,
    args::{download_args, DownloadRequest},
    errors::{self, ErrorCode},
    process,
    progress::{parse_line, Line},
    subs::{self, SubtitleFile},
};
use rusqlite::Connection;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Runtime};
use tokio::sync::Notify;

pub const EVT_JOB: &str = "job:updated";
pub const EVT_PROGRESS: &str = "job:progress";
pub const EVT_REMOVED: &str = "job:removed";

const PROGRESS_EVERY: Duration = Duration::from_millis(250);
const PERSIST_EVERY: Duration = Duration::from_secs(2);
/// Network failures are retried automatically this many times in total.
const MAX_AUTO_ATTEMPTS: i64 = 3;
const SUBS_TIMEOUT: Duration = Duration::from_secs(120);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stop {
    Pause,
    Cancel,
}

#[derive(Default)]
struct Running {
    pid: Option<u32>,
    stop: Option<Stop>,
    tmp_files: HashSet<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgressEvent {
    pub id: String,
    pub fraction: Option<f64>,
    pub downloaded_bytes: Option<u64>,
    pub total_bytes: Option<u64>,
    pub speed_bps: Option<f64>,
    pub eta_s: Option<u64>,
}

struct Outcome {
    success: bool,
    final_path: Option<String>,
    stderr: String,
}

pub struct Scheduler<R: Runtime = tauri::Wry> {
    app: AppHandle<R>,
    data_dir: PathBuf,
    db: Mutex<Connection>,
    running: Mutex<HashMap<String, Running>>,
    /// Jobs waiting out a retry delay after a network error.
    backoff: Mutex<HashMap<String, Instant>>,
    wake: Notify,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl<R: Runtime> Scheduler<R> {
    pub fn new(app: AppHandle<R>, data_dir: PathBuf, conn: Connection) -> Arc<Self> {
        Arc::new(Self {
            app,
            data_dir,
            db: Mutex::new(conn),
            running: Mutex::new(HashMap::new()),
            backoff: Mutex::new(HashMap::new()),
            wake: Notify::new(),
        })
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub fn db(&self) -> MutexGuard<'_, Connection> {
        lock(&self.db)
    }

    pub fn settings(&self) -> Settings {
        db::load_settings(&self.db())
    }

    pub fn wake(&self) {
        self.wake.notify_one();
    }

    pub fn emit_job(&self, id: &str) {
        let job = db::get_job(&self.db(), id).ok().flatten();
        match job {
            Some(j) => {
                let _ = self.app.emit(EVT_JOB, j);
            }
            None => {
                let _ = self.app.emit(EVT_REMOVED, id);
            }
        }
    }

    fn is_running(&self, id: &str) -> bool {
        lock(&self.running).contains_key(id)
    }

    /// Main loop: fill free slots whenever something changes (or every 2 s).
    pub async fn run(self: Arc<Self>) {
        loop {
            self.fill_slots();
            tokio::select! {
                _ = self.wake.notified() => {}
                _ = tokio::time::sleep(Duration::from_secs(2)) => {}
            }
        }
    }

    fn fill_slots(self: &Arc<Self>) {
        let settings = self.settings();
        let started: Vec<Job> = {
            let mut running = lock(&self.running);
            let free = settings.concurrency().saturating_sub(running.len());
            if free == 0 {
                return;
            }
            let mut skip: Vec<String> = running.keys().cloned().collect();
            {
                let mut backoff = lock(&self.backoff);
                backoff.retain(|_, until| *until > Instant::now());
                skip.extend(backoff.keys().cloned());
            }
            let conn = self.db();
            let next = match db::next_queued(&conn, free, &skip) {
                Ok(n) => n,
                Err(e) => {
                    eprintln!("[idm] next_queued failed: {e}");
                    return;
                }
            };
            for job in &next {
                running.insert(job.id.clone(), Running::default());
                let _ = db::start_attempt(&conn, &job.id);
            }
            next
        }; // locks released before emitting / spawning
        for job in started {
            self.emit_job(&job.id);
            tauri::async_runtime::spawn(self.clone().run_job(job, settings.clone()));
        }
    }

    // ---- user actions ---------------------------------------------------

    fn request_stop(&self, id: &str, stop: Stop) -> bool {
        let pid = {
            let mut running = lock(&self.running);
            match running.get_mut(id) {
                Some(r) => {
                    r.stop = Some(stop);
                    r.pid
                }
                None => return false,
            }
        };
        if let Some(pid) = pid {
            process::kill_tree(pid);
        }
        true
    }

    pub fn pause(&self, id: &str) {
        if !self.request_stop(id, Stop::Pause) {
            let conn = self.db();
            if matches!(db::get_job(&conn, id), Ok(Some(j)) if j.status == Status::Queued) {
                let _ = db::set_status(&conn, id, Status::Paused);
            }
            drop(conn);
            self.emit_job(id);
        }
    }

    pub fn cancel(&self, id: &str) {
        if !self.request_stop(id, Stop::Cancel) {
            let job = db::get_job(&self.db(), id).ok().flatten();
            if let Some(j) = job.filter(|j| j.status != Status::Done) {
                let _ = db::set_status(&self.db(), id, Status::Canceled);
                cleanup_partials(Path::new(&j.output_dir), j.video_id.as_deref(), &HashSet::new());
            }
            self.emit_job(id);
        }
    }

    /// Resume a paused job, or retry a failed/canceled one.
    pub fn requeue(&self, id: &str) {
        lock(&self.backoff).remove(id);
        let job = db::get_job(&self.db(), id).ok().flatten();
        if let Some(j) = job {
            if matches!(j.status, Status::Paused | Status::Failed | Status::Canceled) && !self.is_running(id) {
                let conn = self.db();
                if j.status == Status::Canceled {
                    let _ = db::set_progress(&conn, id, 0.0, None);
                }
                let _ = db::set_status(&conn, id, Status::Queued);
            }
        }
        self.emit_job(id);
        self.wake();
    }

    pub fn remove(&self, id: &str) -> Result<(), String> {
        if self.is_running(id) {
            return Err("Pause or cancel the download before removing it.".into());
        }
        db::delete_job(&self.db(), id).map_err(|e| e.to_string())?;
        self.emit_job(id);
        Ok(())
    }

    pub fn pause_all(&self) {
        let ids: Vec<String> = lock(&self.running).keys().cloned().collect();
        for id in &ids {
            self.request_stop(id, Stop::Pause);
        }
        let moved = db::bulk_status(&self.db(), &[Status::Queued], Status::Paused).unwrap_or_default();
        for id in moved {
            self.emit_job(&id);
        }
    }

    pub fn resume_all(&self) {
        let moved = db::bulk_status(&self.db(), &[Status::Paused], Status::Queued).unwrap_or_default();
        for id in moved {
            self.emit_job(&id);
        }
        self.wake();
    }

    /// Called on app exit: stop every process. Jobs stay "downloading" in the
    /// database and are switched to "paused" on the next start.
    pub fn kill_all(&self) {
        let pids: Vec<u32> = lock(&self.running).values().filter_map(|r| r.pid).collect();
        for pid in pids {
            process::kill_tree(pid);
        }
    }

    // ---- running one job ---------------------------------------------------

    async fn run_job(self: Arc<Self>, job: Job, _settings: Settings) {
        let id = job.id.clone();
        let outcome = match self.prepare(&job) {
            Ok((exe, args)) => self.execute(&job, &exe, &args).await,
            Err(msg) => Outcome { success: false, final_path: None, stderr: format!("ERROR: {msg}") },
        };

        let state = lock(&self.running).remove(&id).unwrap_or_default();
        {
            let conn = self.db();
            match state.stop {
                Some(Stop::Pause) => {
                    let _ = db::set_status(&conn, &id, Status::Paused);
                }
                Some(Stop::Cancel) => {
                    let _ = db::set_status(&conn, &id, Status::Canceled);
                    let _ = db::set_progress(&conn, &id, 0.0, None);
                    let video_id = db::get_job(&conn, &id).ok().flatten().and_then(|j| j.video_id);
                    cleanup_partials(Path::new(&job.output_dir), video_id.as_deref(), &state.tmp_files);
                }
                None if outcome.success => {
                    let note = outcome.final_path.is_none().then_some("Already downloaded");
                    let _ = db::finish(&conn, &id, outcome.final_path.as_deref(), note);
                }
                None => {
                    let code = errors::classify(&outcome.stderr);
                    let attempts = db::get_job(&conn, &id).ok().flatten().map_or(0, |j| j.attempts);
                    if code == ErrorCode::Network && attempts < MAX_AUTO_ATTEMPTS {
                        // Try again later, waiting longer each time (10 s, 20 s).
                        let delay = Duration::from_secs(10 * attempts.max(1) as u64);
                        lock(&self.backoff).insert(id.clone(), Instant::now() + delay);
                        let _ = db::set_status(&conn, &id, Status::Queued);
                        let _ = conn.execute(
                            "UPDATE jobs SET error_code = 'network', error_detail = ?2 WHERE id = ?1",
                            [&id, &format!("Network problem, retrying in {} s…", delay.as_secs())],
                        );
                    } else {
                        let _ = db::fail(&conn, &id, code.as_str(), &errors::summary(&outcome.stderr));
                    }
                }
            }
        }
        self.emit_job(&id);

        // Subtitles run after the slot is freed and never fail the video.
        if state.stop.is_none() && outcome.success && outcome.final_path.is_some() && job.subtitles {
            self.clone().fetch_subtitles(id.clone()).await;
        }

        let pending = {
            let conn = self.db();
            db::get_job(&conn, &id).ok().flatten().and_then(|j| notify::batch_finished(&conn, &j))
        };
        if let Some(n) = pending {
            notify::show(&self.app, n);
        }
        self.wake();
    }

    /// Downloads the subtitles of a finished job (also "retry subtitles").
    pub async fn fetch_subtitles(self: Arc<Self>, id: String) {
        let Some(job) = db::get_job(&self.db(), &id).ok().flatten() else { return };
        let Some(video) = job.file_path.clone().map(PathBuf::from) else { return };
        let (settings, cookie_src) = {
            let conn = self.db();
            (db::load_settings(&conn), cookies::for_platform(&conn, &job.platform))
        };
        let (files, error) = match self.subtitle_steps(&job, &video, &settings, &cookie_src).await {
            Ok(r) => r,
            Err(e) => (None, Some(e)),
        };
        let _ = db::set_subtitles(&self.db(), &id, files.as_deref(), error.as_deref());
        self.emit_job(&id);
    }

    async fn subtitle_steps(
        &self,
        job: &Job,
        video: &Path,
        settings: &Settings,
        cookie_src: &ytdlp::args::Cookies,
    ) -> Result<(Option<Vec<SubtitleFile>>, Option<String>), String> {
        let exe = ytdlp::ytdlp_path().map_err(|e| e.to_string())?;
        let bin_dir = ytdlp::bin_dir().map_err(|e| e.to_string())?;
        let explain = |stderr: &str| {
            if stderr.contains("429") || stderr.contains("Too Many Requests") {
                "YouTube is limiting subtitle downloads right now. Try again in a few minutes.".to_string()
            } else {
                errors::summary(stderr)
            }
        };

        // 1. What tracks exist?
        let info_run = process::command(&exe, &subs::info_args(&job.url, cookie_src)).output();
        let out = tokio::time::timeout(SUBS_TIMEOUT, info_run)
            .await
            .map_err(|_| "Timed out reading the subtitle list.".to_string())?
            .map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err(explain(&String::from_utf8_lossy(&out.stderr)));
        }
        let info: serde_json::Value = serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())?;
        let picks = subs::plan(&info, &settings.subtitle_langs);
        if picks.is_empty() {
            return Ok((Some(vec![]), None));
        }

        // 2. Fetch exactly those, reusing the info we already have.
        let tmp = self.data_dir.join("tmp");
        std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
        let info_path = tmp.join(format!("{}.info.json", job.id));
        std::fs::write(&info_path, &out.stdout).map_err(|e| e.to_string())?;
        let dir = video.parent().unwrap_or(Path::new("."));
        let stem = video.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let dl = process::command(&exe, &subs::download_args(&info_path, dir, &stem, &picks, &bin_dir)).output();
        let dl = tokio::time::timeout(SUBS_TIMEOUT, dl).await;
        let _ = std::fs::remove_file(&info_path);
        let dl = dl.map_err(|_| "Timed out downloading subtitles.".to_string())?.map_err(|e| e.to_string())?;

        // 3. Name them our way; keep whatever arrived even if one track failed.
        let files = subs::collect(video, &picks);
        if files.is_empty() {
            return Err(if dl.status.success() {
                "Subtitles were listed but couldn't be saved.".into()
            } else {
                explain(&String::from_utf8_lossy(&dl.stderr))
            });
        }
        let mut note = (!dl.status.success() || files.len() < picks.len())
            .then(|| "Some subtitle languages couldn't be downloaded.".to_string());

        // 4. Optionally put them inside the video too.
        if settings.embed_subtitles {
            if let Err(e) = self.embed(video, &files).await {
                note = Some(format!("Saved as .srt, but embedding failed: {e}"));
            }
        }
        Ok((Some(files), note))
    }

    async fn embed(&self, video: &Path, files: &[SubtitleFile]) -> Result<(), String> {
        let ffmpeg = ytdlp::ffmpeg_path().map_err(|e| e.to_string())?;
        let ext = video.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_else(|| "mp4".into());
        let tmp = video.with_extension(format!("idm-embed.{ext}"));
        let out = process::command(&ffmpeg, &subs::embed_args(video, files, &tmp))
            .output()
            .await
            .map_err(|e| e.to_string())?;
        if !out.status.success() || !tmp.is_file() {
            let _ = std::fs::remove_file(&tmp);
            return Err(errors::summary(&String::from_utf8_lossy(&out.stderr)));
        }
        std::fs::rename(&tmp, video).map_err(|e| e.to_string())
    }

    fn prepare(&self, job: &Job) -> Result<(PathBuf, Vec<String>), String> {
        let exe = ytdlp::ytdlp_path().map_err(|e| e.to_string())?;
        if !exe.exists() {
            return Err(format!("yt-dlp is missing at {}", exe.display()));
        }
        let bin_dir = ytdlp::bin_dir().map_err(|e| e.to_string())?;
        let output_dir = PathBuf::from(&job.output_dir);
        std::fs::create_dir_all(&output_dir)
            .map_err(|e| format!("Permission denied: can't create {} ({e})", output_dir.display()))?;
        let cookies = cookies::for_platform(&self.db(), &job.platform);
        let index_prefix = job
            .playlist_index
            .map(|i| format!("{:0width$} - ", i, width = job.index_width.max(2) as usize));
        let args = download_args(&DownloadRequest {
            url: &job.url,
            output_dir: &output_dir,
            preset: job.preset,
            ffmpeg_dir: &bin_dir,
            index_prefix,
            cookies,
        });
        Ok((exe, args))
    }

    async fn execute(&self, job: &Job, exe: &Path, args: &[String]) -> Outcome {
        let id = job.id.as_str();
        let mut child = match process::command(exe, args).spawn() {
            Ok(c) => c,
            Err(e) => {
                return Outcome { success: false, final_path: None, stderr: format!("ERROR: Could not start yt-dlp: {e}") }
            }
        };

        // Record the pid; if a stop arrived before we got here, honour it now.
        let pending_stop = {
            let mut running = lock(&self.running);
            let r = running.entry(id.to_string()).or_default();
            r.pid = child.id();
            r.stop.is_some()
        };
        if pending_stop {
            if let Some(pid) = child.id() {
                process::kill_tree(pid);
            }
        }

        let stdout = child.stdout.take().expect("stdout is piped");
        let stderr = child.stderr.take().expect("stderr is piped");
        let err_task = tauri::async_runtime::spawn(async move {
            let mut tail: Vec<String> = Vec::new();
            process::for_each_line(stderr, |l| {
                tail.push(l.to_string());
                if tail.len() > 60 {
                    tail.remove(0);
                }
            })
            .await;
            tail.join("\n")
        });

        let mut final_path = None;
        let mut parts: u32 = 1;
        let mut done_parts: u32 = 0;
        let mut merging = false;
        let mut last_emit = Instant::now() - PROGRESS_EVERY;
        let mut last_persist = Instant::now();

        process::for_each_line(stdout, |line| match parse_line(line) {
            Line::Progress(p) => {
                if let Some(tmp) = &p.tmp_file {
                    if let Some(r) = lock(&self.running).get_mut(id) {
                        r.tmp_files.insert(tmp.clone());
                    }
                }
                // Video+audio downloads are two files: show one combined bar.
                let overall = if p.finished {
                    done_parts = (done_parts + 1).min(parts);
                    Some(done_parts as f64 / parts as f64)
                } else {
                    p.fraction.map(|f| ((done_parts as f64 + f) / parts as f64).min(1.0))
                };
                if p.finished || last_emit.elapsed() >= PROGRESS_EVERY {
                    last_emit = Instant::now();
                    let _ = self.app.emit(
                        EVT_PROGRESS,
                        ProgressEvent {
                            id: id.to_string(),
                            fraction: overall,
                            downloaded_bytes: p.downloaded_bytes,
                            total_bytes: p.total_bytes,
                            speed_bps: p.speed_bps,
                            eta_s: p.eta_s,
                        },
                    );
                }
                if last_persist.elapsed() >= PERSIST_EVERY {
                    last_persist = Instant::now();
                    if let Some(f) = overall {
                        let _ = db::set_progress(&self.db(), id, f, p.total_bytes);
                    }
                }
            }
            Line::Title(title) => {
                let _ = db::set_title(&self.db(), id, &title);
                self.emit_job(id);
            }
            Line::Formats { video_id, parts: n } => {
                parts = n.max(1);
                let _ = self
                    .db()
                    .execute("UPDATE jobs SET video_id = COALESCE(video_id, ?2) WHERE id = ?1", [id, &video_id]);
            }
            Line::PostProcessing if !merging => {
                merging = true;
                let _ = db::set_status(&self.db(), id, Status::Merging);
                self.emit_job(id);
            }
            Line::FinalPath(p) => final_path = Some(p),
            _ => {}
        })
        .await;

        let status = child.wait().await;
        let stderr = err_task.await.unwrap_or_default();
        Outcome { success: matches!(status, Ok(s) if s.success()), final_path, stderr }
    }
}

/// Deletes leftover partial files after a cancel: the ones yt-dlp reported,
/// plus anything in the folder tagged with this video's id.
fn cleanup_partials(dir: &Path, video_id: Option<&str>, known: &HashSet<String>) {
    for f in known {
        let _ = std::fs::remove_file(f);
        let _ = std::fs::remove_file(format!("{f}.ytdl"));
    }
    let Some(vid) = video_id.filter(|v| !v.is_empty()) else { return };
    let tag = format!("[{vid}]");
    if let Ok(entries) = std::fs::read_dir(dir) {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let partial = name.ends_with(".part") || name.ends_with(".ytdl") || name.contains(".part-Frag");
            if partial && name.contains(&tag) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}
