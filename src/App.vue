<script setup lang="ts">
import { computed } from "vue";
import AnalysisProgress from "./components/AnalysisProgress.vue";
import AnalysisResults from "./components/AnalysisResults.vue";
import AppHeader from "./components/AppHeader.vue";
import FailedFiles from "./components/FailedFiles.vue";
import HeroSection from "./components/HeroSection.vue";
import UploadPanel from "./components/UploadPanel.vue";
import { useAudioAnalysis } from "./composables/useAudioAnalysis";

const {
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
  selectRecording,
  cancel,
  reset,
} = useAudioAnalysis();
const isIdle = computed(() => !processing.value && !selected.value);
</script>

<template>
  <main>
    <AppHeader />
    <template v-if="isIdle">
      <HeroSection />
      <UploadPanel :is-dragging="isDragging" @choose="chooseFiles">
        <p v-if="error" class="error" role="alert">{{ error }}</p>
        <FailedFiles :failures="failures" />
      </UploadPanel>
    </template>
    <section v-else class="results-wrap">
      <p v-if="error" class="error" role="alert">{{ error }}</p>
      <AnalysisProgress
        v-if="processing"
        :compact="selected !== null"
        :finished="finishedCount"
        :total="batchTotal"
        :progress="progress"
        @cancel="cancel"
      />
      <FailedFiles :failures="failures" />
      <AnalysisResults
        v-if="selected"
        :selected="selected"
        :recordings="recordings"
        @reset="reset"
        @select="selectRecording"
      />
    </section>
    <div v-if="isDragging && !isIdle" class="drop-overlay">
      <div>
        <strong>Drop to start a new analysis</strong>
        <span>This replaces the current results.</span>
      </div>
    </div>
  </main>
</template>
