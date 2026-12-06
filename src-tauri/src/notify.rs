//! Windows notifications when a download (or a whole playlist) finishes.

use crate::db;
use crate::model::Job;
use rusqlite::Connection;
use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_notification::NotificationExt;

/// What to show, decided while the database is locked.
pub struct Pending {
    title: String,
    body: String,
}

/// Returns a notification to show if the job's batch just finished and
/// notifications are on. Only reads the database: call it with the lock
/// held, then call [`show`] *after* releasing the lock (showing talks to the
/// UI thread, which may itself be waiting for the database).
pub fn batch_finished(conn: &Connection, job: &Job) -> Option<Pending> {
    let settings = db::load_settings(conn);
    if !settings.notifications {
        return None;
    }
    let (finished, ok, total) = db::batch_summary(conn, &job.batch_id).ok()?;
    if !finished || ok == 0 {
        return None;
    }
    let ar = settings.language == "ar";
    let (title, body) = if job.batch_kind == "playlist" {
        let name = job.batch_title.clone().unwrap_or_default();
        if ar {
            ("اكتملت قائمة التشغيل".to_string(), format!("{name}: تم تنزيل {ok} من {total}"))
        } else {
            ("Playlist finished".to_string(), format!("{name}: {ok} of {total} downloaded"))
        }
    } else {
        let name = job.title.clone().unwrap_or_else(|| job.url.clone());
        (if ar { "اكتمل التنزيل" } else { "Download finished" }.to_string(), name)
    };
    Some(Pending { title, body })
}

/// Shows it, unless the window is already in front of the user.
pub fn show<R: Runtime>(app: &AppHandle<R>, n: Pending) {
    let focused = app
        .get_webview_window("main")
        .and_then(|w| Some(w.is_visible().ok()? && w.is_focused().ok()?))
        .unwrap_or(false);
    if focused || app.try_state::<tauri_plugin_notification::Notification<R>>().is_none() {
        return;
    }
    let _ = app.notification().builder().title(n.title).body(n.body).show();
}
