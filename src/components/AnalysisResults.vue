<script setup lang="ts">
import { formatChannels, formatDuration, type Recording } from "../lib/loudness";
import AnalysisMetrics from "./AnalysisMetrics.vue";
import RecordingComparison from "./RecordingComparison.vue";
import StreamingPreview from "./StreamingPreview.vue";

defineProps<{ selected: Recording; recordings: Recording[] }>();
defineEmits<{ reset: []; select: [recording: Recording] }>();
</script>

<template>
  <div class="filebar">
    <div class="file-icon" aria-hidden="true">♫</div>
    <div class="file-details">
      <strong :title="selected.path">{{ selected.name }}</strong>
      <span>
        {{ formatDuration(selected.durationSeconds) }} · {{ selected.sampleRate / 1000 }} kHz ·
        {{ formatChannels(selected.channels) }}
      </span>
    </div>
    <button class="text-button" @click="$emit('reset')">
      Analyze another <span aria-hidden="true">↗</span>
    </button>
  </div>
  <AnalysisMetrics
    :integrated="selected.integratedLufs"
    :peak="selected.truePeakDbtp"
    :lra="selected.loudnessRange"
  />
  <RecordingComparison
    v-if="recordings.length > 1"
    :recordings="recordings"
    :selected-path="selected.path"
    @select="$emit('select', $event)"
  />
  <StreamingPreview :recording="selected" />
  <p class="disclaimer">
    EBU R128 / ITU-R BS.1770 analysis is performed locally. No audio leaves your device.
  </p>
</template>
