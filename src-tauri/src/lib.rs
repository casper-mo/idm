mod commands;
mod cookies;
mod db;
mod engine;
mod model;
mod notify;
mod scheduler;
mod service;
mod tray;

#[cfg(test)]
mod integration_tests;
mod ytdlp;

use model::Status;
use scheduler::Scheduler;
use std::sync::Arc;
use tauri::{Manager, RunEvent, WindowEvent};

pub fn run() {
    let app = tauri::Builder::default()
        // Must be first: a second launch focuses the running window instead.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| tray::show_main(app)))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let dir = app.path().app_local_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let conn = db::open(&dir.join("idm.db"))?;
            // Anything that was running or waiting when the app closed comes
            // back paused; the user resumes it with one click.
            db::bulk_status(&conn, &[Status::Downloading, Status::Merging, Status::Queued], Status::Paused)?;

            ytdlp::set_engine_dir(engine::engine_dir(&dir));
            let sched = Scheduler::new(app.handle().clone(), dir.clone(), conn);
            app.manage(sched.clone());
            tauri::async_runtime::spawn(sched.clone().run());

            // Seed the updatable yt-dlp copy, then check for a new version at
            // most once a day (if enabled).
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                if let Err(e) = engine::ensure_copy(&dir).await {
                    eprintln!("[idm] engine copy: {e}");
                    return;
                }
                let mut settings = sched.settings();
                let day = 24 * 60 * 60 * 1000;
                let due = settings.engine_last_check.is_none_or(|t| model::now_ms() - t > day);
                if settings.auto_update_engine && due {
                    engine::update(&handle).await;
                    settings = sched.settings();
                    settings.engine_last_check = Some(model::now_ms());
                    let _ = db::save_settings(&sched.db(), &settings);
                }
            });

            tray::create(app.handle())?;
            Ok(())
        })
        .on_window_event(|window, event| {
            // "Minimize to tray": closing the window hides it; downloads continue.
            if let WindowEvent::CloseRequested { api, .. } = event {
                let to_tray = window
                    .app_handle()
                    .try_state::<Arc<Scheduler>>()
                    .is_some_and(|s| s.settings().minimize_to_tray);
                if to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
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
            commands::retry_subtitles,
            commands::pause_all,
            commands::resume_all,
            commands::clear_history,
            commands::get_settings,
            commands::set_settings,
            commands::open_file,
            commands::reveal_in_folder,
            commands::engine_status,
            commands::update_engine,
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
