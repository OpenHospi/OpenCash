<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->
<script setup lang="ts">
import { Mail } from '@lucide/vue';
import { useData } from 'vitepress';
import { computed } from 'vue';

const { page, lang } = useData();
const english = computed(() => lang.value.startsWith('en'));

// Only the page's title and address go into the mail; the reader writes the rest.
const mail = computed(() => {
    const url = `https://docs.opencash.nl/${page.value.relativePath.replace(/(index)?\.md$/, '')}`;
    const subject = `${english.value ? 'Docs' : 'Documentatie'}: ${page.value.title}`;
    return `mailto:support@opencash.nl?subject=${encodeURIComponent(subject)}&body=${encodeURIComponent(`${url}\n\n`)}`;
});
</script>

<template>
    <p class="doc-feedback">
        {{ english ? 'Something wrong or unclear?' : 'Klopt er iets niet of is iets onduidelijk?' }}
        <a :href="mail"><Mail :size="16" aria-hidden="true" />{{ english ? 'Let us know' : 'Laat het ons weten' }}</a>
    </p>
</template>

<style scoped>
.doc-feedback {
    margin: 32px 0 16px;
    padding: 12px 16px;
    border-radius: 10px;
    background: var(--vp-c-bg-soft);
    color: var(--vp-c-text-2);
    font-size: 14px;
}

.doc-feedback a {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    margin-left: 4px;
    font-weight: 600;
    color: var(--vp-c-brand-1);
    text-decoration: underline;
}
</style>
