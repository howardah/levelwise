export const themes = [
  { id: "mondrian", name: "Mondrian" },
  { id: "studio", name: "Studio" },
  { id: "brutalist", name: "Brutalist" },
  { id: "calm", name: "Calm" },
] as const;

export type ThemeId = (typeof themes)[number]["id"];

const STORAGE_KEY = "levelwise-theme";

/** The remembered theme, or the default when there is none or it no longer exists. */
export function loadTheme(): ThemeId {
  let stored: string | null = null;
  try {
    stored = localStorage.getItem(STORAGE_KEY);
  } catch {
    // Storage can be unavailable; the default theme still works.
  }
  return themes.find(({ id }) => id === stored)?.id ?? "mondrian";
}

export function applyTheme(theme: ThemeId) {
  document.documentElement.dataset.theme = theme;
}

export function saveTheme(theme: ThemeId) {
  try {
    localStorage.setItem(STORAGE_KEY, theme);
  } catch {
    // The choice then only lasts until the app closes.
  }
}
