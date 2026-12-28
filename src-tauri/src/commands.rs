use crate::analysis::{measure_file, Analysis};
use serde::Serialize;
use std::{
    path::Path,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
};

/// Every analysis whose id is at or below this value has been cancelled.
#[derive(Default)]
pub(crate) struct CancelledThrough(Arc<AtomicU64>);

#[derive(Clone, Serialize)]
struct Progress {
    id: u64,
    percentage: u8,
}

#[tauri::command]
pub(crate) async fn analyze_audio(
    window: tauri::Window,
    cancelled: tauri::State<'_, CancelledThrough>,
    id: u64,
    path: String,
) -> Result<Analysis, String> {
    let cancelled_through = Arc::clone(&cancelled.0);
    tauri::async_runtime::spawn_blocking(move || {
        measure_file(
            |percentage| {
                let _ = window.emit("analysis-progress", Progress { id, percentage });
            },
            || id <= cancelled_through.load(Ordering::Relaxed),
            Path::new(&path),
        )
    })
    .await
    .map_err(|error| format!("Analysis task failed: {error}"))?
}

/// Cancel all analyses started with an id up to and including `through`.
#[tauri::command]
pub(crate) fn cancel_analyses(cancelled: tauri::State<'_, CancelledThrough>, through: u64) {
    cancelled.0.fetch_max(through, Ordering::Relaxed);
}
