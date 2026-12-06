mod commands;
mod cookies;
mod db;
mod model;
mod scheduler;
mod ytdlp;

use model::Status;
use scheduler::Scheduler;
use std::sync::Arc;
use tauri::{Manager, RunEvent};

pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let dir = app.path().app_local_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let conn = db::open(&dir.join("idm.db"))?;
            // Anything that was running or waiting when the app closed comes
            // back paused; the user resumes it with one click.
            db::bulk_status(&conn, &[Status::Downloading, Status::Merging, Status::Queued], Status::Paused)?;

            let sched = Scheduler::new(app.handle().clone(), dir.clone(), conn);
            app.manage(sched.clone());
            tauri::async_runtime::spawn(sched.run());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::probe_url,
            commands::add_batch,
            commands::list_jobs,
            commands::pause_job,
            commands::resume_job,
            commands::retry_job,
            commands::cancel_job,
            commands::remove_job,
            commands::pause_all,
            commands::resume_all,
            commands::clear_history,
            commands::get_settings,
            commands::set_settings,
            commands::open_file,
            commands::reveal_in_folder,
            commands::engine_status,
            commands::import_cookies,
            commands::list_cookies,
            commands::remove_cookies,
        ])
        .build(tauri::generate_context!())
        .expect("error while building IDM");

    app.run(|handle, event| {
        if let RunEvent::Exit = event {
            if let Some(sched) = handle.try_state::<Arc<Scheduler>>() {
                sched.kill_all();
            }
        }
    });
}
