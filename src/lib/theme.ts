import { readonly, ref } from "vue";
import { loadSettings, saveSettings } from "./settingsBackend";

export const themes = [
  { id: "mondrian", name: "Mondrian" },
  { id: "studio", name: "Studio" },
  { id: "brutalist", name: "Brutalist" },
  { id: "calm", name: "Calm" },
] as const;

export type ThemeId = (typeof themes)[number]["id"];

const current = ref<ThemeId>("mondrian");
export const currentTheme = readonly(current);

function applyTheme(theme: ThemeId) {
  current.value = theme;
  document.documentElement.dataset.theme = theme;
}

/** Apply the remembered theme, or the default when there is none or it no longer exists. */
export async function restoreTheme() {
  let stored: string | null = null;
  try {
    stored = (await loadSettings()).theme;
  } catch (error) {
    console.error("Could not load settings", error);
  }
  applyTheme(themes.find(({ id }) => id === stored)?.id ?? "mondrian");
}

/** Apply a theme and remember it for the next launch. */
export async function selectTheme(theme: ThemeId) {
  applyTheme(theme);
  try {
    await saveSettings({ theme });
  } catch (error) {
    // The choice then only lasts until the app closes.
    console.error("Could not save settings", error);
  }
}
