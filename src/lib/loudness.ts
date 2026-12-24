export type Analysis = {
  /** Null when the recording is silent or too short to measure. */
  integratedLufs: number | null;
  loudnessRange: number;
  truePeakDbtp: number;
  durationSeconds: number;
  sampleRate: number;
  channels: number;
  /** Evenly spaced linear peaks across the whole recording. */
  waveform: number[];
};

export type Recording = Analysis & { name: string; path: string };

export type AnalysisFailure = { name: string; message: string };

export type StreamingService = {
  service: string;
  target: number;
  note: string;
  color: string;
  canBoost: boolean;
};

export const audioExtensions = ["wav", "aiff", "aif", "mp3", "m4a", "aac", "flac", "ogg"];

export const streamingServices: StreamingService[] = [
  { service: "Spotify", target: -14, note: "Normal", color: "#8de36a", canBoost: true },
  { service: "Apple Music", target: -16, note: "Sound Check", color: "#ff9d85", canBoost: true },
  { service: "YouTube", target: -14, note: "Music", color: "#fa6b7e", canBoost: false },
  { service: "TIDAL", target: -14, note: "Normal", color: "#c4b5fd", canBoost: false },
  {
    service: "Amazon Music",
    target: -14,
    note: "Normalization",
    color: "#65c8ff",
    canBoost: false,
  },
  { service: "Deezer", target: -15, note: "Normalization", color: "#f6ba65", canBoost: true },
];

export function gainAdjustment(target: number, canBoost: boolean, loudness: number | null) {
  if (loudness === null) return 0;
  const adjustment = target - loudness;
  return canBoost ? adjustment : Math.min(0, adjustment);
}

export function formatDb(value: number | null, suffix = "") {
  if (value === null) return "—";
  // Adding zero turns a rounded "-0.0" into "0.0".
  const rounded = Number(value.toFixed(1)) + 0;
  return `${rounded > 0 ? "+" : ""}${rounded.toFixed(1)}${suffix}`;
}

export function fileName(path: string) {
  return path.split(/[\\/]/).pop() ?? path;
}

export function isSupportedAudioFile(path: string) {
  const extension = /\.([^.]+)$/.exec(fileName(path))?.[1];
  return extension !== undefined && audioExtensions.includes(extension.toLowerCase());
}

export function formatDuration(seconds: number) {
  const total = Math.floor(seconds);
  const hours = Math.floor(total / 3600);
  const minutes = Math.floor((total % 3600) / 60);
  const paddedSeconds = String(total % 60).padStart(2, "0");
  return hours
    ? `${hours}:${String(minutes).padStart(2, "0")}:${paddedSeconds}`
    : `${minutes}:${paddedSeconds}`;
}

export function formatChannels(channels: number) {
  if (channels === 1) return "Mono";
  if (channels === 2) return "Stereo";
  return `${channels} channels`;
}

/** Scale linear peaks to bar heights in percent, keeping quiet passages visible. */
export function waveformHeights(peaks: number[]) {
  const maximum = Math.max(...peaks, 0.0001);
  return peaks.map((peak) => Math.max(8, Math.round(100 * Math.sqrt(peak / maximum))));
}
