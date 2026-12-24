import { convertFileSrc } from "@tauri-apps/api/tauri";
import { onBeforeUnmount, ref, watch, type Ref } from "vue";
import type { Recording } from "../lib/loudness";

type AudioPreviewOptions = {
  recording: Readonly<Ref<Recording>>;
  /** Normalization gain in dB. */
  gain: Readonly<Ref<number>>;
};

/** Time constants, in seconds, for gain changes that do not click. */
const GAIN_SMOOTHING = 0.015;
const CROSSFADE_SMOOTHING = 0.045;
const CROSSFADE_MS = 250;

/** Plays the selected recording on one of two decks, crossfading when the selection changes. */
export function useAudioPreview({ recording, gain }: AudioPreviewOptions) {
  const isPlaying = ref(false);
  const currentTime = ref(0);
  const error = ref("");
  const playbackPositions = new Map<string, number>();
  const decks: (HTMLAudioElement | undefined)[] = [undefined, undefined];
  let audioContext: AudioContext | undefined;
  let gainNodes: GainNode[] = [];
  let activeDeck = 0;
  // Invalidates a pending deck change when a newer action replaces it.
  let latestRequest = 0;
  let fadeOutTimer: number | undefined;

  const linearGain = () => Math.pow(10, gain.value / 20);
  const activePlayer = () => decks[activeDeck];
  const isLoaded = (player: HTMLAudioElement | undefined) =>
    player?.dataset.path === recording.value.path;

  function setDeck(deck: number, element: unknown) {
    decks[deck] = element instanceof HTMLAudioElement ? element : undefined;
  }

  function setupAudioGraph() {
    if (audioContext) return audioContext;
    const context = new AudioContext();
    gainNodes = decks.map((deck) => {
      const node = context.createGain();
      node.gain.value = 0;
      context.createMediaElementSource(deck!).connect(node).connect(context.destination);
      return node;
    });
    audioContext = context;
    return context;
  }

  function fadeTo(deck: number, value: number, smoothing: number) {
    if (audioContext) {
      gainNodes[deck].gain.setTargetAtTime(value, audioContext.currentTime, smoothing);
    }
  }

  function savedPosition({ path, durationSeconds }: Recording) {
    const position = playbackPositions.get(path) ?? 0;
    return position >= durationSeconds - 0.05 ? 0 : position;
  }

  function load(player: HTMLAudioElement, target: Recording) {
    return new Promise<void>((resolve, reject) => {
      const settle = (event: Event) => {
        player.removeEventListener("loadedmetadata", settle);
        player.removeEventListener("error", settle);
        if (event.type === "error") {
          delete player.dataset.path;
          reject(new Error("The recording could not be loaded"));
          return;
        }
        player.currentTime = savedPosition(target);
        resolve();
      };
      const source = convertFileSrc(target.path);
      // On Windows, assets have a different http(s) origin. Web Audio mutes cross-origin media
      // unless it was requested with CORS.
      if (source.startsWith("http")) player.crossOrigin = "anonymous";
      player.dataset.path = target.path;
      player.addEventListener("loadedmetadata", settle);
      player.addEventListener("error", settle);
      player.src = source;
      player.load();
    });
  }

  async function play() {
    const request = ++latestRequest;
    const target = recording.value;
    error.value = "";
    try {
      const context = setupAudioGraph();
      // Not awaited: this may stay pending if the system cannot start audio output yet.
      void context.resume().catch(() => {});

      if (!isLoaded(activePlayer())) {
        // Playback continues on the active deck while the other one loads.
        window.clearTimeout(fadeOutTimer);
        const incoming = 1 - activeDeck;
        decks[incoming]!.pause();
        await load(decks[incoming]!, target);
        if (request !== latestRequest) return;

        const outgoing = activeDeck;
        activeDeck = incoming;
        gainNodes[incoming].gain.cancelScheduledValues(0);
        gainNodes[incoming].gain.setValueAtTime(0, context.currentTime);
        fadeTo(outgoing, 0, CROSSFADE_SMOOTHING);
        fadeOutTimer = window.setTimeout(() => decks[outgoing]?.pause(), CROSSFADE_MS);
        fadeTo(incoming, linearGain(), CROSSFADE_SMOOTHING);
      } else {
        fadeTo(activeDeck, linearGain(), GAIN_SMOOTHING);
      }
      await activePlayer()!.play();
    } catch {
      // Pausing or switching again while playback starts also rejects.
      if (request !== latestRequest) return;
      decks.forEach((deck) => deck?.pause());
      isPlaying.value = false;
      error.value = "Your system cannot play this file. The measurements above are unaffected.";
    }
  }

  function pause() {
    latestRequest += 1;
    decks.forEach((deck) => deck?.pause());
    isPlaying.value = false;
  }

  function toggle() {
    if (isPlaying.value) pause();
    else void play();
  }

  function seek(seconds: number) {
    const { path, durationSeconds } = recording.value;
    const position = Math.max(0, Math.min(durationSeconds, seconds));
    playbackPositions.set(path, position);
    currentTime.value = position;
    const player = activePlayer();
    if (player && isLoaded(player)) player.currentTime = position;
  }

  function onPlay(deck: number) {
    if (deck === activeDeck) isPlaying.value = true;
  }

  function onPause(deck: number) {
    if (deck === activeDeck) isPlaying.value = false;
  }

  function onTimeUpdate(deck: number) {
    const player = decks[deck];
    if (deck !== activeDeck || !player?.dataset.path) return;
    playbackPositions.set(player.dataset.path, player.currentTime);
    // While another recording loads, the active deck still plays the previous one.
    if (isLoaded(player)) currentTime.value = player.currentTime;
  }

  watch(gain, () => {
    if (isLoaded(activePlayer())) fadeTo(activeDeck, linearGain(), GAIN_SMOOTHING);
  });
  watch(
    () => recording.value.path,
    () => {
      error.value = "";
      currentTime.value = savedPosition(recording.value);
      if (isPlaying.value) void play();
    },
  );
  onBeforeUnmount(() => {
    pause();
    window.clearTimeout(fadeOutTimer);
    void audioContext?.close();
  });

  return { isPlaying, currentTime, error, setDeck, toggle, seek, onPlay, onPause, onTimeUpdate };
}
