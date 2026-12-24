import { computed, onBeforeUnmount, onMounted, ref, shallowRef } from "vue";
import {
  analyzeAudio,
  cancelAnalyses,
  chooseAudioFiles,
  listenToAudioFileDrops,
} from "../lib/audioBackend";
import {
  fileName,
  isSupportedAudioFile,
  type AnalysisFailure,
  type Recording,
} from "../lib/loudness";

/** Leave a core for the interface, and avoid thrashing the disk on machines with many cores. */
function analysisConcurrency() {
  return Math.min(6, Math.max(1, (navigator.hardwareConcurrency || 2) - 1));
}

export function useAudioAnalysis() {
  // One slot per file, so that recordings keep the chosen order whichever finishes first.
  const slots = shallowRef<(Recording | undefined)[]>([]);
  const recordings = computed(() => slots.value.filter((slot) => slot !== undefined));
  const selected = shallowRef<Recording | null>(null);
  const failures = ref<AnalysisFailure[]>([]);
  const fileProgress = ref<number[]>([]);
  const progress = computed(() => {
    const total = fileProgress.value.reduce((sum, value) => sum + value, 0);
    return Math.floor(total / Math.max(1, fileProgress.value.length));
  });
  const batchTotal = ref(0);
  const finishedCount = computed(() => recordings.value.length + failures.value.length);
  const isDragging = ref(false);
  const processing = ref(false);
  const error = ref("");
  let currentBatch = 0;
  let unmounted = false;
  let unlistenFileDrop: (() => void) | undefined;

  async function analyzeFile(batch: number, index: number, path: string) {
    const name = fileName(path);
    try {
      const result = await analyzeAudio(path, (percentage) => {
        if (batch === currentBatch) fileProgress.value[index] = percentage;
      });
      if (batch !== currentBatch) return;
      const recording = { name, path, ...result };
      const updated = [...slots.value];
      updated[index] = recording;
      slots.value = updated;
      selected.value ??= recording;
    } catch (reason) {
      if (batch !== currentBatch) return;
      const message = typeof reason === "string" ? reason : "This file could not be decoded.";
      failures.value.push({ name, message });
    }
    fileProgress.value[index] = 100;
  }

  function stopCurrentBatch() {
    currentBatch += 1;
    if (processing.value) void cancelAnalyses().catch(() => {});
    processing.value = false;
  }

  async function analyzeBatch(paths: string[]) {
    const uniquePaths = [...new Set(paths)];
    if (!uniquePaths.length) return;
    const supported = uniquePaths.filter(isSupportedAudioFile);
    if (!supported.length) {
      // Keep any existing results: nothing can replace them.
      error.value = "None of those files are a supported audio format.";
      return;
    }

    reset();
    const batch = currentBatch;
    failures.value = uniquePaths
      .filter((path) => !isSupportedAudioFile(path))
      .map((path) => ({ name: fileName(path), message: "Unsupported file type" }));
    slots.value = supported.map(() => undefined);
    fileProgress.value = supported.map(() => 0);
    batchTotal.value = uniquePaths.length;
    processing.value = true;

    let next = 0;
    async function work() {
      while (batch === currentBatch && next < supported.length) {
        const index = next++;
        await analyzeFile(batch, index, supported[index]);
      }
    }
    await Promise.all(
      Array.from({ length: Math.min(analysisConcurrency(), supported.length) }, work),
    );
    if (batch === currentBatch) processing.value = false;
  }

  async function chooseFiles() {
    try {
      await analyzeBatch(await chooseAudioFiles());
    } catch {
      error.value = "The file picker could not be opened.";
    }
  }

  function selectRecording(recording: Recording) {
    selected.value = recording;
  }

  function reset() {
    stopCurrentBatch();
    slots.value = [];
    selected.value = null;
    failures.value = [];
    fileProgress.value = [];
    batchTotal.value = 0;
    error.value = "";
  }

  onMounted(async () => {
    const unlisten = await listenToAudioFileDrops(analyzeBatch, (value) => {
      isDragging.value = value;
    });
    if (unmounted) unlisten();
    else unlistenFileDrop = unlisten;
  });
  onBeforeUnmount(() => {
    unmounted = true;
    stopCurrentBatch();
    unlistenFileDrop?.();
  });

  return {
    recordings,
    selected,
    failures,
    batchTotal,
    finishedCount,
    isDragging,
    processing,
    progress,
    error,
    chooseFiles,
    analyzeBatch,
    selectRecording,
    /** Stop analyzing, but keep the recordings that already finished. */
    cancel: stopCurrentBatch,
    reset,
  };
}
