import { describe, expect, it } from "vitest";
import {
  fileName,
  formatDb,
  formatDuration,
  gainAdjustment,
  isSupportedAudioFile,
  waveformHeights,
} from "./loudness";

describe("gainAdjustment", () => {
  it("matches the target when a service can boost quiet audio", () => {
    expect(gainAdjustment(-14, true, -18)).toBe(4);
  });

  it("does not boost quiet audio when a service only turns audio down", () => {
    expect(gainAdjustment(-14, false, -18)).toBe(0);
  });

  it("returns no adjustment before analysis completes", () => {
    expect(gainAdjustment(-14, true, null)).toBe(0);
  });
});

describe("formatters", () => {
  it("formats decibels and missing measurements", () => {
    expect(formatDb(1.25, " dB")).toBe("+1.3 dB");
    expect(formatDb(null, " dB")).toBe("—");
    expect(formatDb(-0.04, " dB")).toBe("0.0 dB");
  });

  it("formats duration and cross-platform file names", () => {
    expect(formatDuration(125.4)).toBe("2:05");
    expect(formatDuration(59.7)).toBe("0:59");
    expect(formatDuration(3725)).toBe("1:02:05");
    expect(fileName("C:\\Music\\master.wav")).toBe("master.wav");
    expect(fileName("/music/master.wav")).toBe("master.wav");
  });
});

describe("isSupportedAudioFile", () => {
  it("matches known extensions regardless of case", () => {
    expect(isSupportedAudioFile("/music/Master.WAV")).toBe(true);
    expect(isSupportedAudioFile("/music/cover.jpg")).toBe(false);
    expect(isSupportedAudioFile("/music.wav/folder")).toBe(false);
  });
});

describe("waveformHeights", () => {
  it("scales to the loudest peak and keeps silence visible", () => {
    expect(waveformHeights([0, 0.125, 0.5])).toEqual([8, 50, 100]);
    expect(waveformHeights([0, 0])).toEqual([8, 8]);
  });
});
