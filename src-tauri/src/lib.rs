mod analysis;
mod commands;
mod settings;
mod waveform;

pub fn run() {
    tauri::Builder::default()
        .manage(commands::CancelledThrough::default())
        .invoke_handler(tauri::generate_handler![
            commands::analyze_audio,
            commands::cancel_analyses,
            settings::load_settings,
            settings::save_settings
        ])
        .run(tauri::generate_context!())
        .expect("error while running Tauri application");
}
