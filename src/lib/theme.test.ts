import { afterEach, describe, expect, it, vi } from "vitest";
import { loadTheme, saveTheme } from "./theme";

afterEach(() => vi.unstubAllGlobals());

function stubStorage(initial?: string) {
  let value = initial ?? null;
  vi.stubGlobal("localStorage", {
    getItem: () => value,
    setItem: (_key: string, next: string) => (value = next),
  });
}

describe("theme storage", () => {
  it("remembers the chosen theme", () => {
    stubStorage();
    expect(loadTheme()).toBe("mondrian");
    saveTheme("calm");
    expect(loadTheme()).toBe("calm");
  });

  it("falls back to the default for unknown themes and missing storage", () => {
    stubStorage("removed-theme");
    expect(loadTheme()).toBe("mondrian");
    vi.stubGlobal("localStorage", undefined);
    expect(() => saveTheme("calm")).not.toThrow();
    expect(loadTheme()).toBe("mondrian");
  });
});
