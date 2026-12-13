<script setup lang="ts">
import { onMounted, computed } from "vue";
import { useData } from "vitepress";
import { currentVersion, loadVersions, pathIn, versionsFile } from "./versions";

/** "bar": the top bar (wide screens); "screen": the menu that opens on narrow screens. */
const props = defineProps<{ place: "bar" | "screen" }>();

const { site } = useData();

onMounted(loadVersions);

const options = computed(() => versionsFile.value?.versions ?? []);

function label(name: string): string {
  if (name === "main") return "main (unreleased)";
  return name === versionsFile.value?.latest ? `${name} (latest)` : name;
}

function go(event: Event) {
  const name = (event.target as HTMLSelectElement).value;
  const target = options.value.find((v) => v.name === name);
  if (target) {
    window.location.href =
      pathIn(target, window.location.pathname, site.value.base) + window.location.hash;
  }
}
</script>

<template>
  <div class="qk-version" :class="`qk-version-${props.place}`">
    <select
      v-if="options.length > 0"
      class="qk-version-select"
      aria-label="Manual version"
      :value="currentVersion"
      @change="go"
    >
      <option v-if="!options.some((v) => v.name === currentVersion)" :value="currentVersion">
        {{ currentVersion }}
      </option>
      <option v-for="v in options" :key="v.name" :value="v.name">{{ label(v.name) }}</option>
    </select>
    <span v-else class="qk-version-label">{{ currentVersion }}</span>
  </div>
</template>

<style scoped>
.qk-version {
  display: flex;
  align-items: center;
}
.qk-version-bar {
  margin-left: 16px;
}
.qk-version-screen {
  margin-top: 24px;
}
/* Narrow screens: the selector moves into the menu, so the bar keeps room for the menu button. */
@media (max-width: 767px) {
  .qk-version-bar {
    display: none;
  }
}
@media (min-width: 768px) {
  .qk-version-screen {
    display: none;
  }
}
.qk-version-select,
.qk-version-label {
  font-size: 13px;
  font-weight: 500;
  color: var(--vp-c-text-1);
  border: 1px solid var(--vp-c-divider);
  border-radius: 6px;
  padding: 2px 8px;
  background: var(--vp-c-bg-soft);
}
.qk-version-select:focus-visible {
  outline: 2px solid var(--vp-c-brand-1);
  outline-offset: 1px;
}
</style>
