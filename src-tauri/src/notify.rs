//! Windows notifications when a download (or a whole playlist) finishes.

use crate::db;
use crate::model::Job;
use rusqlite::Connection;
use tauri::{AppHandle, Manager};
use tauri_plugin_notification::NotificationExt;

/// Shows a notification if the job's batch just finished, notifications are
/// on, and the window isn't already in front of the user.
pub fn batch_finished(app: &AppHandle, conn: &Connection, job: &Job) {
    let settings = db::load_settings(conn);
    if !settings.notifications {
        return;
    }
    let Ok((finished, ok, total)) = db::batch_summary(conn, &job.batch_id) else { return };
    if !finished || ok == 0 {
        return;
    }
    let focused = app
        .get_webview_window("main")
        .and_then(|w| Some(w.is_visible().ok()? && w.is_focused().ok()?))
        .unwrap_or(false);
    if focused {
        return;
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
    let _ = app.notification().builder().title(title).body(body).show();
}
