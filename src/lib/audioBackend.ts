import { open } from "@tauri-apps/api/dialog";
import { listen } from "@tauri-apps/api/event";
import { invoke } from "@tauri-apps/api/tauri";
import { appWindow } from "@tauri-apps/api/window";
import { audioExtensions, type Analysis } from "./loudness";

type ProgressPayload = { id: number; percentage: number };

// Ids must keep increasing across page reloads, because the backend remembers cancelled ids.
let lastAnalysisId = Date.now();

export async function chooseAudioFiles(): Promise<string[]> {
  const paths = await open({
    multiple: true,
    filters: [{ name: "Audio", extensions: audioExtensions }],
  });
  if (typeof paths === "string") return [paths];
  return Array.isArray(paths) ? paths : [];
}

export async function analyzeAudio(path: string, onProgress: (percentage: number) => void) {
  const id = ++lastAnalysisId;
  const unlisten = await listen<ProgressPayload>("analysis-progress", ({ payload }) => {
    if (payload.id === id) onProgress(payload.percentage);
  });
  try {
    return await invoke<Analysis>("analyze_audio", { id, path });
  } finally {
    unlisten();
  }
}

/** Stop every analysis started so far. Their promises reject. */
export function cancelAnalyses() {
  return invoke<void>("cancel_analyses", { through: lastAnalysisId });
}

export function listenToAudioFileDrops(
  onDrop: (paths: string[]) => void,
  onDraggingChange: (isDragging: boolean) => void,
) {
  return appWindow.onFileDropEvent(({ payload }) => {
    if (payload.type === "hover") onDraggingChange(true);
    if (payload.type === "cancel") onDraggingChange(false);
    if (payload.type === "drop") {
      onDraggingChange(false);
      onDrop(payload.paths);
    }
  });
}
