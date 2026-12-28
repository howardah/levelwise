<script setup lang="ts">
import { formatDb } from "../lib/loudness";

defineProps<{ integrated: number | null; peak: number; lra: number }>();
</script>

<template>
  <div class="metrics">
    <article>
      <p>INTEGRATED LOUDNESS</p>
      <strong>{{ formatDb(integrated) }} <b>LUFS</b></strong>
      <span>
        {{ integrated === null ? "Too quiet or short to measure" : "Gated EBU R128 measurement" }}
      </span>
    </article>
    <article>
      <p>TRUE PEAK</p>
      <strong>{{ formatDb(peak) }} <b>dBTP</b></strong>
      <span>Oversampled peak scan</span>
    </article>
    <article>
      <p>LOUDNESS RANGE</p>
      <strong>{{ lra.toFixed(1) }} <b>LU</b></strong>
      <span>EBU Tech 3342 range</span>
    </article>
  </div>
</template>
