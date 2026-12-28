<script setup lang="ts">
import { currentTheme, selectTheme, themes } from "../lib/theme";
</script>

<template>
  <fieldset class="theme-switch">
    <legend class="eyebrow">DESIGN</legend>
    <div>
      <label v-for="{ id, name } in themes" :key="id">
        <input
          type="radio"
          name="theme"
          :value="id"
          :checked="currentTheme === id"
          @change="selectTheme(id)"
        />
        <span class="swatch" :class="`swatch-${id}`"></span>
        {{ name }}
      </label>
    </div>
  </fieldset>
</template>
