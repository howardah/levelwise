import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import * as backend from "./settingsBackend";
import { currentTheme, restoreTheme, selectTheme } from "./theme";

vi.mock("./settingsBackend", () => ({
  loadSettings: vi.fn<typeof backend.loadSettings>(),
  saveSettings: vi.fn<typeof backend.saveSettings>(),
}));

const dataset: { theme?: string } = {};

beforeEach(() => {
  delete dataset.theme;
  vi.stubGlobal("document", { documentElement: { dataset } });
  vi.spyOn(console, "error").mockImplementation(() => {});
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe("theme settings", () => {
  it("applies and saves the chosen theme", async () => {
    vi.mocked(backend.saveSettings).mockResolvedValue();
    await selectTheme("brutalist");
    expect(dataset.theme).toBe("brutalist");
    expect(currentTheme.value).toBe("brutalist");
    expect(backend.saveSettings).toHaveBeenCalledWith({ theme: "brutalist" });
  });

  it("restores the saved theme", async () => {
    vi.mocked(backend.loadSettings).mockResolvedValue({ theme: "calm" });
    await restoreTheme();
    expect(dataset.theme).toBe("calm");
    expect(currentTheme.value).toBe("calm");
  });

  it.each([null, "removed-theme"])("falls back to the default for %s", async (theme) => {
    vi.mocked(backend.loadSettings).mockResolvedValue({ theme });
    await restoreTheme();
    expect(dataset.theme).toBe("mondrian");
    expect(currentTheme.value).toBe("mondrian");
  });

  it("falls back to the default when settings cannot be loaded", async () => {
    vi.mocked(backend.loadSettings).mockRejectedValue("no config folder");
    await restoreTheme();
    expect(dataset.theme).toBe("mondrian");
  });

  it("keeps the chosen theme on screen when it cannot be saved", async () => {
    vi.mocked(backend.saveSettings).mockRejectedValue("disk full");
    await selectTheme("calm");
    expect(dataset.theme).toBe("calm");
  });
});
