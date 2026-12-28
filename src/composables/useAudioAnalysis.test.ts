import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createRenderer, defineComponent, h } from "vue";
import * as backend from "../lib/audioBackend";
import type { Analysis } from "../lib/loudness";
import { useAudioAnalysis } from "./useAudioAnalysis";

// A factory keeps the Tauri API, which needs a window, from loading.
vi.mock("../lib/audioBackend", () => ({
  analyzeAudio: vi.fn<typeof backend.analyzeAudio>(),
  cancelAnalyses: vi.fn<typeof backend.cancelAnalyses>(),
  chooseAudioFiles: vi.fn<typeof backend.chooseAudioFiles>(),
  listenToAudioFileDrops: vi.fn<typeof backend.listenToAudioFileDrops>(),
}));

type Job = {
  resolve: (analysis: Analysis) => void;
  reject: (reason: string) => void;
  onProgress: (percentage: number) => void;
};

const analysis: Analysis = {
  integratedLufs: -14,
  loudnessRange: 5,
  truePeakDbtp: -1,
  durationSeconds: 60,
  sampleRate: 48_000,
  channels: 2,
  waveform: [],
};
const jobs = new Map<string, Job>();
const flush = () => new Promise((resolve) => setTimeout(resolve));

// The composable needs a component instance, but none of its behavior needs a DOM.
const { createApp } = createRenderer<object, object>({
  createElement: () => ({}),
  createText: () => ({}),
  createComment: () => ({}),
  insert: () => {},
  remove: () => {},
  patchProp: () => {},
  setText: () => {},
  setElementText: () => {},
  parentNode: () => null,
  nextSibling: () => null,
});
let unmount: () => void;

function setup() {
  let state!: ReturnType<typeof useAudioAnalysis>;
  const app = createApp(
    defineComponent({
      setup() {
        state = useAudioAnalysis();
        return () => h("div");
      },
    }),
  );
  app.mount({});
  unmount = () => app.unmount();
  return state;
}

beforeEach(() => {
  jobs.clear();
  vi.stubGlobal("navigator", { hardwareConcurrency: 3 });
  vi.mocked(backend.listenToAudioFileDrops).mockResolvedValue(() => {});
  vi.mocked(backend.cancelAnalyses).mockReset().mockResolvedValue();
  vi.mocked(backend.analyzeAudio).mockImplementation(
    (path, onProgress) =>
      new Promise((resolve, reject) => jobs.set(path, { resolve, reject, onProgress })),
  );
});
afterEach(() => {
  unmount();
  vi.unstubAllGlobals();
});

describe("useAudioAnalysis", () => {
  it("runs files concurrently, within limits, and keeps the chosen order", async () => {
    const state = setup();
    const batch = state.analyzeBatch(["/a.wav", "/b.wav", "/c.wav"]);
    expect([...jobs.keys()]).toEqual(["/a.wav", "/b.wav"]);

    jobs.get("/b.wav")!.resolve(analysis);
    await flush();
    expect(state.selected.value?.name).toBe("b.wav");
    expect(jobs.has("/c.wav")).toBe(true);

    jobs.get("/a.wav")!.onProgress(50);
    expect(state.progress.value).toBe(50);
    jobs.get("/c.wav")!.resolve(analysis);
    jobs.get("/a.wav")!.resolve(analysis);
    await batch;
    expect(state.recordings.value.map(({ name }) => name)).toEqual(["a.wav", "b.wav", "c.wav"]);
    expect(state.selected.value?.name).toBe("b.wav");
    expect(state.processing.value).toBe(false);
  });

  it("keeps finished recordings when another file fails", async () => {
    const state = setup();
    const batch = state.analyzeBatch(["/a.wav", "/b.wav", "/notes.txt"]);
    jobs.get("/a.wav")!.resolve(analysis);
    await flush();
    jobs.get("/b.wav")!.reject("Broken");
    await batch;
    expect(state.selected.value?.name).toBe("a.wav");
    expect(state.failures.value).toEqual([
      { name: "notes.txt", message: "Unsupported file type" },
      { name: "b.wav", message: "Broken" },
    ]);
  });

  it("ignores results of a batch that was replaced", async () => {
    const state = setup();
    const first = state.analyzeBatch(["/old.wav"]);
    const second = state.analyzeBatch(["/new.wav"]);
    expect(backend.cancelAnalyses).toHaveBeenCalledOnce();
    jobs.get("/old.wav")!.resolve(analysis);
    await first;
    expect(state.recordings.value).toEqual([]);
    expect(state.processing.value).toBe(true);
    jobs.get("/new.wav")!.resolve(analysis);
    await second;
    expect(state.recordings.value.map(({ name }) => name)).toEqual(["new.wav"]);
  });

  it("keeps results when only unsupported files are dropped", async () => {
    const state = setup();
    const batch = state.analyzeBatch(["/a.wav"]);
    jobs.get("/a.wav")!.resolve(analysis);
    await batch;
    await state.analyzeBatch(["/cover.jpg"]);
    expect(state.recordings.value).toHaveLength(1);
    expect(state.error.value).not.toBe("");
  });
});
