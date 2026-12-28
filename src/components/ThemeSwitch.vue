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
  <fieldset class="theme-switch">
    <legend class="eyebrow">DESIGN</legend>
    <div>
      <label v-for="{ id, name } in themes" :key="id">
        <input v-model="theme" type="radio" name="theme" :value="id" />
        <span class="swatch" :class="`swatch-${id}`"></span>
        {{ name }}
      </label>
    </div>
  </fieldset>
</template>
