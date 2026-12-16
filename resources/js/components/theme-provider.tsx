// SPDX-FileCopyrightText: shadcn
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only AND MIT

import { createContext, useContext, useEffect, useState, type ReactNode } from 'react';

export const themes = ['system', 'light', 'dark'] as const;

/** The appearance a person picks: the system setting, light or dark. */
export type Theme = (typeof themes)[number];

// The root view's inline script reads the same key before the first paint.
const storageKey = 'opencash-theme';

/** Tells a stored or chosen value apart from anything else. */
export const isTheme = (value: string | null): value is Theme => themes.some((theme) => theme === value);

function stored(): Theme {
    const value = typeof localStorage === 'undefined' ? null : localStorage.getItem(storageKey);
    return isTheme(value) ? value : 'system';
}

/**
 * Sets the tokens' `data-theme` (left off for the system setting, where the tokens follow
 * prefers-color-scheme) and the `.dark` class of shadcn's `dark:` variant to match.
 */
function apply(theme: Theme) {
    const root = document.documentElement;
    const dark = theme === 'dark' || (theme === 'system' && matchMedia('(prefers-color-scheme: dark)').matches);
    if (theme === 'system') {
        root.removeAttribute('data-theme');
    } else {
        root.setAttribute('data-theme', theme);
    }
    root.classList.toggle('dark', dark);
    root.style.colorScheme = dark ? 'dark' : 'light';
}

const ThemeContext = createContext<{ theme: Theme; setTheme: (theme: Theme) => void } | undefined>(undefined);

/** Keeps the chosen theme in localStorage and on the root element, after shadcn's Vite dark mode. */
export function ThemeProvider({ children }: { children: ReactNode }) {
    const [theme, setTheme] = useState<Theme>(stored);

    useEffect(() => {
        apply(theme);
        if (theme !== 'system') {
            return;
        }
        const media = matchMedia('(prefers-color-scheme: dark)');
        const onChange = () => apply('system');
        media.addEventListener('change', onChange);
        return () => media.removeEventListener('change', onChange);
    }, [theme]);

    const choose = (next: Theme) => {
        localStorage.setItem(storageKey, next);
        setTheme(next);
    };

    return <ThemeContext value={{ theme, setTheme: choose }}>{children}</ThemeContext>;
}

/** Reads and sets the theme; only inside the ThemeProvider. */
export function useTheme() {
    const context = useContext(ThemeContext);
    if (context === undefined) {
        throw new Error('useTheme must be used within a ThemeProvider');
    }
    return context;
}
