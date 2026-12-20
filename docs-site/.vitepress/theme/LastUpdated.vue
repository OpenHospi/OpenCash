<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->
<script setup lang="ts">
import { useData } from 'vitepress';
import { computed, onMounted, shallowRef } from 'vue';

// Replaces VitePress's own, which puts a colon after the text: "Bijgewerkt op 20 december 2026".
const { theme, page, lang } = useData();
const date = computed(() => new Date(page.value.lastUpdated ?? 0));
const shown = shallowRef('');

// Formatted after mounting, so the reader's time zone cannot mismatch the prerendered page.
onMounted(() => {
    shown.value = new Intl.DateTimeFormat(lang.value, { dateStyle: 'long' }).format(date.value);
});
</script>

<template>
    <p class="VPLastUpdated">
        {{ theme.lastUpdated?.text }}
        <time :datetime="date.toISOString()">{{ shown }}</time>
    </p>
</template>

<style scoped>
.VPLastUpdated {
    font-size: 0.875rem;
    font-weight: 500;
    line-height: 2.2857143;
    color: var(--vp-c-text-2);
}
</style>
