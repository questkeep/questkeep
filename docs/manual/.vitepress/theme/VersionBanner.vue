<script setup lang="ts">
import { computed, onMounted } from "vue";
import { useData } from "vitepress";
import { currentVersion, loadVersions, pathIn, versionsFile } from "./versions";

const { site } = useData();

onMounted(loadVersions);

const latest = computed(() => {
  const file = versionsFile.value;
  return file?.versions.find((v) => v.name === file.latest) ?? null;
});

const kind = computed(() => {
  if (currentVersion === "main") return "main";
  if (latest.value && currentVersion !== latest.value.name && currentVersion !== "dev") return "old";
  return null;
});

const latestHref = computed(() => {
  if (!latest.value) return null;
  const path = typeof window === "undefined" ? site.value.base : window.location.pathname;
  return pathIn(latest.value, path, site.value.base);
});
</script>

<template>
  <div v-if="kind" class="qk-version-banner custom-block warning">
    <p v-if="kind === 'main'">
      This page describes the unreleased state of Questkeep (the <code>main</code> branch).
      <template v-if="latestHref">
        For the version you can download, see the <a :href="latestHref">manual of {{ latest?.name }}</a>.
      </template>
    </p>
    <p v-else>
      This is the manual of Questkeep {{ currentVersion }}.
      <a v-if="latestHref" :href="latestHref">Go to the latest version ({{ latest?.name }})</a>.
    </p>
  </div>
</template>

<style scoped>
.qk-version-banner {
  margin-bottom: 24px;
}
</style>
