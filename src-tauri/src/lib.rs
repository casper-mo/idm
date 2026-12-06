mod commands;
mod jobs;
mod ytdlp;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            commands::start_download,
            commands::engine_status,
            commands::open_file,
            commands::reveal_in_folder,
        ])
        .run(tauri::generate_context!())
        .expect("error while running IDM");
}
