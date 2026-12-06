//! End-to-end tests of the queue: the real scheduler, database, argument
//! builder and output parser, on Tauri's mock runtime, with a fake yt-dlp
//! (tests-support/fake-yt-dlp.sh). Unix only, since the fake is a shell script.
#![cfg(all(test, unix))]

use crate::db;
use crate::model::{Job, NewJob, Status};
use crate::scheduler::Scheduler;
use crate::service::{self, AddBatchRequest};
use crate::ytdlp::{self, args::Preset};
use std::path::PathBuf;
use std::sync::{Arc, Once};
use std::time::{Duration, Instant};
use tauri::test::{mock_builder, mock_context, noop_assets, MockRuntime};

static INSTALL: Once = Once::new();

/// Puts the fake yt-dlp where the app looks for the bundled one.
fn install_fake() {
    INSTALL.call_once(|| {
        use std::os::unix::fs::PermissionsExt;
        let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests-support/fake-yt-dlp.sh");
        let dest = ytdlp::bundled_ytdlp_path().unwrap();
        std::fs::copy(&src, &dest).unwrap();
        std::fs::set_permissions(&dest, std::fs::Permissions::from_mode(0o755)).unwrap();
    });
}

struct Harness {
    _app: tauri::App<MockRuntime>,
    sched: Arc<Scheduler<MockRuntime>>,
    dir: PathBuf,
}

fn harness(name: &str) -> Harness {
    install_fake();
    let dir = std::env::temp_dir().join(format!("idm-it-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("downloads")).unwrap();
    let app = mock_builder().build(mock_context(noop_assets())).unwrap();
    let conn = db::open(&dir.join("idm.db")).unwrap();
    let sched = Scheduler::new(app.handle().clone(), dir.clone(), conn);
    tauri::async_runtime::spawn(sched.clone().run());
    Harness { _app: app, sched, dir }
}

impl Harness {
    fn downloads(&self) -> String {
        self.dir.join("downloads").to_string_lossy().into_owned()
    }

    fn add(&self, url: &str) -> String {
        let req = AddBatchRequest {
            source_url: url.into(),
            output_dir: self.downloads(),
            preset: Preset::BestCompat,
            kind: "single".into(),
            title: None,
            playlist_count: None,
            entries: vec![NewJob {
                url: url.into(),
                video_id: None,
                title: None,
                playlist_index: None,
                duration_s: None,
                thumbnail_url: None,
            }],
        };
        service::add_batch(&self.sched, &req).unwrap().remove(0)
    }

    fn job(&self, id: &str) -> Job {
        db::get_job(&self.sched.db(), id).unwrap().unwrap()
    }

    fn wait_for(&self, id: &str, status: Status, secs: u64) -> Job {
        let until = Instant::now() + Duration::from_secs(secs);
        loop {
            let j = self.job(id);
            if j.status == status {
                return j;
            }
            assert!(Instant::now() < until, "timed out waiting for {status:?}; job is {:?}: {:?}", j.status, j.error_detail);
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

impl Drop for Harness {
    fn drop(&mut self) {
        self.sched.kill_all();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn probe_reads_playlist() {
    let h = harness("probe-list");
    let r = tauri::async_runtime::block_on(service::probe_link(
        &h.sched,
        "https://www.youtube.com/playlist?list=PLGOOD",
        &h.downloads(),
    ))
    .unwrap();
    assert_eq!(r.kind, "playlist");
    assert_eq!(r.entries.len(), 2);
    assert!(r.target_dir.ends_with("Test List"), "{}", r.target_dir);
}

/// The link from the bug report: watch?v=…&list=<broken id>. Used to hang
/// (database deadlock); must now fall back to the single video.
#[test]
fn probe_video_in_broken_playlist_falls_back_to_video() {
    let h = harness("probe-broken");
    let r = tauri::async_runtime::block_on(service::probe_link(
        &h.sched,
        "https://www.youtube.com/watch?v=ti-27-kPuV8&list=BROKEN&index=10",
        &h.downloads(),
    ))
    .unwrap();
    assert_eq!(r.kind, "single");
    assert_eq!(r.entries.len(), 1);
}

#[test]
fn single_download_completes_with_file() {
    let h = harness("single");
    let id = h.add("https://www.youtube.com/watch?v=abc");
    let j = h.wait_for(&id, Status::Done, 20);
    let path = PathBuf::from(j.file_path.expect("file path recorded"));
    assert!(path.exists());
    assert_eq!(path.file_name().unwrap().to_string_lossy(), "Title abc [abc].mp4");
    assert_eq!(j.title.as_deref(), Some("Title abc"));
    assert_eq!(j.video_id.as_deref(), Some("abc"));
    assert_eq!(j.progress, 1.0);
}

#[test]
fn playlist_goes_to_numbered_subfolder() {
    let h = harness("playlist");
    let entry = |id: &str, i: i64| NewJob {
        url: format!("https://www.youtube.com/watch?v={id}"),
        video_id: Some(id.into()),
        title: None,
        playlist_index: Some(i),
        duration_s: None,
        thumbnail_url: None,
    };
    let req = AddBatchRequest {
        source_url: "https://www.youtube.com/playlist?list=PLGOOD".into(),
        output_dir: h.downloads(),
        preset: Preset::P720,
        kind: "playlist".into(),
        title: Some("Test: List".into()),
        playlist_count: Some(2),
        entries: vec![entry("aaa", 1), entry("bbb", 2)],
    };
    let ids = service::add_batch(&h.sched, &req).unwrap();
    for id in &ids {
        h.wait_for(id, Status::Done, 20);
    }
    let folder = h.dir.join("downloads").join("Test List");
    assert!(folder.join("01 - Title aaa [aaa].mp4").exists());
    assert!(folder.join("02 - Title bbb [bbb].mp4").exists());
}

#[test]
fn pause_then_resume_finishes() {
    let h = harness("pause");
    let id = h.add("https://www.youtube.com/watch?v=slow1");
    h.wait_for(&id, Status::Downloading, 10);
    std::thread::sleep(Duration::from_millis(600));
    h.sched.pause(&id);
    let paused = h.wait_for(&id, Status::Paused, 10);
    assert!(paused.progress < 1.0);
    h.sched.requeue(&id);
    h.wait_for(&id, Status::Done, 30);
}

#[test]
fn cancel_stops_and_marks_canceled() {
    let h = harness("cancel");
    let id = h.add("https://www.youtube.com/watch?v=slow2");
    h.wait_for(&id, Status::Downloading, 10);
    h.sched.cancel(&id);
    let j = h.wait_for(&id, Status::Canceled, 10);
    assert_eq!(j.progress, 0.0);
    // Retry starts it again from scratch.
    h.sched.requeue(&id);
    h.wait_for(&id, Status::Done, 30);
}

#[test]
fn concurrency_limit_is_respected() {
    let h = harness("concurrency");
    {
        let mut s = h.sched.settings();
        s.max_concurrent = 1;
        db::save_settings(&h.sched.db(), &s).unwrap();
    }
    let ids: Vec<String> = (0..3).map(|i| h.add(&format!("https://www.youtube.com/watch?v=slowc{i}"))).collect();
    h.wait_for(&ids[0], Status::Downloading, 10);
    for _ in 0..10 {
        let active = ids.iter().filter(|id| matches!(h.job(id).status, Status::Downloading | Status::Merging)).count();
        assert!(active <= 1, "{active} downloads running with a limit of 1");
        std::thread::sleep(Duration::from_millis(100));
    }
    h.sched.pause_all();
}

#[test]
fn failures_are_classified_and_network_errors_retry() {
    let h = harness("failures");
    let login = h.add("https://www.instagram.com/reel/loginfail");
    let j = h.wait_for(&login, Status::Failed, 10);
    assert_eq!(j.error_code.as_deref(), Some("login_required"));

    let net = h.add("https://www.youtube.com/watch?v=netfail");
    // After the first failure it goes back to the queue with a retry note.
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        let j = h.job(&net);
        if j.attempts >= 1 && j.status == Status::Queued && j.error_code.as_deref() == Some("network") {
            assert!(j.error_detail.unwrap_or_default().contains("retrying"));
            break;
        }
        assert!(Instant::now() < until, "network failure was not queued for retry: {:?}", j.status);
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn settings_and_cookie_lookup_do_not_deadlock() {
    // Regression: cookies::for_platform used to lock the database twice.
    let h = harness("locks");
    let conn = h.sched.db();
    let c = crate::cookies::for_platform(&conn, "instagram");
    assert_eq!(c, crate::ytdlp::args::Cookies::None);
}
