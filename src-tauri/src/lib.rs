mod analysis;
mod commands;
mod meter;
mod waveform;

pub fn run() {
    tauri::Builder::default()
        .manage(commands::CancelledThrough::default())
        .invoke_handler(tauri::generate_handler![
            commands::analyze_audio,
            commands::cancel_analyses
        ])
        .run(tauri::generate_context!())
        .expect("error while running Tauri application");
}
