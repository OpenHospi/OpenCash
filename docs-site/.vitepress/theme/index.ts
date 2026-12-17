// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { useData } from 'vitepress';
import DefaultTheme from 'vitepress/theme-without-fonts';
import { watchEffect } from 'vue';

// After the default theme, so the brand variables override its own.
import '@fontsource-variable/plus-jakarta-sans';
import './custom.css';

export default {
    extends: DefaultTheme,
    setup() {
        const { isDark, frontmatter, lang } = useData();
        if (typeof document === 'undefined') return;
        // The brand tokens follow data-theme; VitePress's own switch sets the dark class.
        // A Technisch page written in English names its language over the locale's.
        watchEffect(() => {
            document.documentElement.dataset.theme = isDark.value ? 'dark' : 'light';
            document.documentElement.lang = (frontmatter.value.lang as string | undefined) ?? lang.value;
        });
    },
};
