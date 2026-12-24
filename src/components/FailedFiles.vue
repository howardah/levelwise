<script setup lang="ts">
import type { AnalysisFailure } from "../lib/loudness";

defineProps<{ failures: AnalysisFailure[] }>();
</script>

<template>
  <div v-if="failures.length" class="failures" role="alert">
    <strong>
      {{
        failures.length === 1
          ? "1 file could not be analyzed"
          : `${failures.length} files could not be analyzed`
      }}
    </strong>
    <ul>
      <li v-for="(failure, index) in failures" :key="index">
        <b>{{ failure.name }}</b> {{ failure.message }}
      </li>
    </ul>
  </div>
</template>
