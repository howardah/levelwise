<script setup lang="ts">
defineProps<{ compact: boolean; finished: number; total: number; progress: number }>();
defineEmits<{ cancel: [] }>();
</script>

<template>
  <div class="processing" :class="{ 'processing-inline': compact }">
    <div
      class="progress"
      role="progressbar"
      aria-label="Analysis progress"
      aria-valuemin="0"
      aria-valuemax="100"
      :aria-valuenow="progress"
    >
      <i :style="{ transform: `scaleX(${progress / 100})` }"></i>
    </div>
    <span>
      {{ total > 1 ? `Analyzing recordings · ${finished} of ${total} done` : "Analyzing" }} ·
      {{ progress }}%
    </span>
    <button class="text-button" @click="$emit('cancel')">
      {{ compact ? "Stop" : "Cancel" }}
    </button>
  </div>
</template>
