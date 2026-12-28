import { invoke } from "@tauri-apps/api/tauri";

/** The settings file as stored. The theme may be missing, or one this version does not have. */
export type Settings = { theme: string | null };

export function loadSettings() {
  return invoke<Settings>("load_settings");
}

export function saveSettings(settings: Settings) {
  return invoke<void>("save_settings", { settings });
}
