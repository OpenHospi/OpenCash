<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->
<script setup lang="ts">
import {
    ArrowRight,
    CalendarCheck,
    ChartColumn,
    KeyRound,
    Landmark,
    NotebookPen,
    PiggyBank,
    Plug,
    ReceiptEuro,
    Rocket,
    Search,
} from '@lucide/vue';
import { useData, withBase } from 'vitepress';
import { computed, type Component } from 'vue';

import { home, type Icon } from './home';

const icons: Record<Icon, Component> = {
    CalendarCheck,
    ChartColumn,
    KeyRound,
    Landmark,
    NotebookPen,
    PiggyBank,
    Plug,
    ReceiptEuro,
    Rocket,
};

const { lang } = useData();
const t = computed(() => home[lang.value.startsWith('en') ? 'en' : 'nl']);

// The navigation bar's search button owns VitePress's search box; this opens the same one.
function openSearch() {
    document.querySelector<HTMLButtonElement>('.VPNavBarSearch button')?.click();
}
</script>

<template>
    <div class="docs-home">
        <section class="hero">
            <h1>{{ t.heading }}</h1>
            <button type="button" class="search" @click="openSearch">
                <Search :size="20" aria-hidden="true" />
                <span>{{ t.search }}</span>
                <kbd aria-hidden="true">/</kbd>
            </button>
        </section>

        <section aria-labelledby="home-asked">
            <h2 id="home-asked">{{ t.asked }}</h2>
            <ul class="asked">
                <li v-for="question in t.questions" :key="question.link">
                    <a :href="withBase(question.link)">
                        <span>{{ question.text }}</span>
                        <ArrowRight :size="16" aria-hidden="true" />
                    </a>
                </li>
            </ul>
        </section>

        <section aria-labelledby="home-topics">
            <h2 id="home-topics">{{ t.topics }}</h2>
            <ul class="tiles">
                <li v-for="tile in t.tiles" :key="tile.link">
                    <a :href="withBase(tile.link)">
                        <component :is="icons[tile.icon]" :size="24" aria-hidden="true" class="icon" />
                        <span class="title">{{ tile.title }}</span>
                        <span class="text">{{ tile.text }}</span>
                    </a>
                </li>
            </ul>
        </section>

        <p class="technical">
            <a :href="withBase(t.technicalLink)">{{ t.technical }}</a>
        </p>
    </div>
</template>

<style scoped>
.docs-home {
    max-width: 1024px;
    margin: 0 auto;
    padding: 48px 24px 64px;
}

.hero {
    text-align: center;
    padding: 24px 0 40px;
}

h1 {
    font-size: clamp(28px, 5vw, 40px);
    font-weight: 800;
    letter-spacing: -0.02em;
    line-height: 1.2;
    margin-bottom: 24px;
}

.search {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    max-width: 560px;
    margin: 0 auto;
    padding: 14px 18px;
    border: 1px solid var(--vp-c-border);
    border-radius: 12px;
    background: var(--vp-c-bg);
    color: var(--vp-c-text-2);
    font-size: 16px;
    text-align: left;
    cursor: text;
}

.search:hover,
.search:focus-visible {
    border-color: var(--vp-c-brand-1);
}

.search span {
    flex: 1;
}

.search kbd {
    border: 1px solid var(--vp-c-divider);
    border-radius: 4px;
    padding: 0 6px;
    font-family: inherit;
    font-size: 13px;
}

h2 {
    font-size: 18px;
    font-weight: 700;
    margin: 32px 0 12px;
}

ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 12px;
}

.asked {
    grid-template-columns: repeat(auto-fill, minmax(280px, 1fr));
}

.asked a {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 12px 16px;
    border-radius: 10px;
    background: var(--vp-c-bg-soft);
    color: var(--vp-c-text-1);
    font-weight: 500;
}

.tiles {
    grid-template-columns: repeat(auto-fill, minmax(260px, 1fr));
}

.tiles a {
    display: flex;
    flex-direction: column;
    gap: 4px;
    height: 100%;
    padding: 20px;
    border: 1px solid var(--vp-c-divider);
    border-radius: 12px;
    background: var(--vp-c-bg);
    color: var(--vp-c-text-1);
}

.tiles .icon {
    color: var(--vp-c-brand-1);
    margin-bottom: 8px;
}

.tiles .title {
    font-weight: 700;
    font-size: 16px;
}

.tiles .text {
    color: var(--vp-c-text-2);
    font-size: 14px;
}

.asked a:hover,
.tiles a:hover {
    border-color: var(--vp-c-brand-1);
    box-shadow: 0 0 0 1px var(--vp-c-brand-1);
}

@media (max-width: 639px) {
    .docs-home {
        padding-top: 24px;
    }

    .search kbd {
        display: none;
    }

    .tiles a {
        display: grid;
        grid-template-columns: auto 1fr;
        column-gap: 16px;
        padding: 16px;
    }

    .tiles .icon {
        grid-row: span 2;
        margin: 2px 0 0;
    }
}

.technical {
    margin-top: 40px;
    text-align: center;
    font-size: 14px;
}

.technical a {
    color: var(--vp-c-text-2);
    text-decoration: underline;
}

.technical a:hover {
    color: var(--vp-c-brand-1);
}
</style>
