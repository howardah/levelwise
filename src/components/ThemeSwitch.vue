<script setup lang="ts">
import { ref, watch } from "vue";
import { applyTheme, loadTheme, saveTheme, themes } from "../lib/theme";

const theme = ref(loadTheme());
watch(theme, (selected) => {
  applyTheme(selected);
  saveTheme(selected);
});
</script>

<template>
  <fieldset class="theme-switch" aria-label="Theme">
    <label v-for="{ id, name } in themes" :key="id" :title="`${name} theme`">
      <input v-model="theme" type="radio" name="theme" :value="id" :aria-label="name" />
      <span class="swatch" :class="`swatch-${id}`"></span>
    </label>
  </fieldset>
</template>
