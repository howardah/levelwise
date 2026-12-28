<script setup lang="ts">
import { computed } from "vue";
import { formatDuration, waveformHeights } from "../lib/loudness";

const SEEK_STEP_SECONDS = 5;

const props = defineProps<{ peaks: number[]; time: number; duration: number }>();
const emit = defineEmits<{ seek: [seconds: number] }>();

const heights = computed(() => waveformHeights(props.peaks));
const position = computed(
  () => `${Math.min(100, (props.time / Math.max(props.duration, 0.001)) * 100)}%`,
);

function onInput(event: Event) {
  emit("seek", (event.target as HTMLInputElement).valueAsNumber);
}

function onKeydown(event: KeyboardEvent) {
  const forward = event.key === "ArrowRight" || event.key === "ArrowUp";
  const backward = event.key === "ArrowLeft" || event.key === "ArrowDown";
  if (!forward && !backward) return;
  event.preventDefault();
  emit("seek", props.time + (forward ? SEEK_STEP_SECONDS : -SEEK_STEP_SECONDS));
}
</script>

<template>
  <div class="wave" :style="{ '--position': position }">
    <!-- The bars only change with the recording, so playback updates skip them. -->
    <div v-for="layer in ['rest', 'played']" :key="layer" v-memo="[heights]" :class="layer">
      <i v-for="(height, index) in heights" :key="index" :style="{ height: height + '%' }"></i>
    </div>
    <input
      type="range"
      aria-label="Seek through preview"
      min="0"
      step="0.01"
      :max="duration"
      :value="time"
      :aria-valuetext="`${formatDuration(time)} of ${formatDuration(duration)}`"
      @input="onInput"
      @keydown="onKeydown"
    />
    <span class="playhead"></span>
  </div>
</template>
