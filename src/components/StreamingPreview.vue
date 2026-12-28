<script setup lang="ts">
import { computed, ref, toRef } from "vue";
import { useAudioPreview } from "../composables/useAudioPreview";
import {
  formatDb,
  formatDuration,
  gainAdjustment,
  streamingServices,
  type Recording,
} from "../lib/loudness";
import WaveformSeek from "./WaveformSeek.vue";

const props = defineProps<{ recording: Recording }>();

const selectedService = ref(streamingServices[0].service);
const measurable = computed(() => props.recording.integratedLufs !== null);
const services = computed(() =>
  streamingServices.map((service) => {
    const gain = gainAdjustment(service.target, service.canBoost, props.recording.integratedLufs);
    return { ...service, gain, label: measurable.value ? formatDb(gain, " dB") : "—" };
  }),
);
const selected = computed(
  () =>
    services.value.find(({ service }) => service === selectedService.value) ?? services.value[0],
);
const gain = computed(() => selected.value.gain);
const boostedPeak = computed(() => props.recording.truePeakDbtp + gain.value);
const { isPlaying, currentTime, error, setDeck, toggle, seek, onPlay, onPause, onTimeUpdate } =
  useAudioPreview({ recording: toRef(props, "recording"), gain });
</script>

<template>
  <div class="section-title">
    <div>
      <p class="eyebrow">NORMALIZATION PREVIEW</p>
      <h2>Streaming service impact</h2>
    </div>
    <p>Estimated gain adjustment relative to each<br />platform’s standard playback level.</p>
  </div>
  <div class="service-grid">
    <button
      v-for="item in services"
      :key="item.service"
      class="service"
      :class="{ active: selected.service === item.service }"
      :aria-pressed="selected.service === item.service"
      @click="selectedService = item.service"
    >
      <span class="service-dot" :style="{ background: item.color, color: item.color }"></span>
      <div>
        <strong>{{ item.service }}</strong>
        <small>{{ item.note }} · {{ item.target }} LUFS</small>
      </div>
      <b :class="{ neutral: item.gain === 0, boost: item.gain > 0 }">{{ item.label }}</b>
    </button>
  </div>
  <div class="preview">
    <div class="preview-summary">
      <h3 v-if="measurable">{{ selected.service }} would apply {{ selected.label }}</h3>
      <h3 v-else>No loudness to normalize</h3>
      <span v-if="gain > 0 && boostedPeak > 0" class="caution">
        This boost would take peaks to {{ formatDb(boostedPeak, " dBTP") }}. The preview may clip,
        and services may boost less.
      </span>
      <span v-else>Press play to hear the recording at this level.</span>
    </div>
    <div class="preview-transport">
      <WaveformSeek
        :peaks="recording.waveform"
        :time="currentTime"
        :duration="recording.durationSeconds"
        @seek="seek"
      />
      <span class="preview-time">
        {{ formatDuration(currentTime) }} / {{ formatDuration(recording.durationSeconds) }}
      </span>
    </div>
    <button
      class="play"
      :aria-label="isPlaying ? 'Pause preview' : 'Play normalized preview'"
      @click="toggle"
    >
      <svg viewBox="0 0 16 16" width="16" height="16" fill="currentColor" aria-hidden="true">
        <path v-if="isPlaying" d="M3.5 2.5h3v11h-3zM9.5 2.5h3v11h-3z" />
        <path v-else d="M4.5 2v12l9-6z" />
      </svg>
    </button>
    <audio
      v-for="deck in [0, 1]"
      :key="deck"
      :ref="(element) => setDeck(deck, element)"
      @play="onPlay(deck)"
      @pause="onPause(deck)"
      @ended="onPause(deck)"
      @timeupdate="onTimeUpdate(deck)"
    ></audio>
  </div>
  <p v-if="error" class="error" role="alert">{{ error }}</p>
</template>
