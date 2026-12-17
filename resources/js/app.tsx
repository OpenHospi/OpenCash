// SPDX-FileCopyrightText: Laravel Holdings Inc.
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import './instrument';
import '../css/app.css';
import { createInertiaApp, router, type ResolvedComponent } from '@inertiajs/react';
import { lazy } from 'react';

import { ThemeProvider } from '@/components/theme-provider';

// Loaded with the first page of the app, so the public site does not carry the frame.
const AppLayout = lazy(() => import('./layouts/AppLayout').then((module) => ({ default: module.AppLayout })));

type PageModule = { default: ResolvedComponent };

// The pages under Fixtures/ serve the browser journeys and exist only in a `--mode e2e` build.
const pages =
    import.meta.env.MODE === 'e2e'
        ? import.meta.glob<PageModule>('./pages/**/*.tsx')
        : import.meta.glob<PageModule>(['./pages/**/*.tsx', '!./pages/Fixtures/**']);

void createInertiaApp({
    serverHead: true,
    progress: {
        color: 'var(--oc-primary)',
    },
    resolve: async (name) => {
        const page = pages[`./pages/${name}.tsx`];
        if (!page) {
            throw new Error(`Page not found: ${name}`);
        }
        return (await page()).default;
    },
    // The public site, the error page, the sign-in pages and the admin dashboard stand outside the app.
    layout: (name) =>
        name.startsWith('Site/') ||
        name === 'Error' ||
        name.startsWith('Auth/') ||
        name.startsWith('Admin/') ||
        name.startsWith('Fixtures/Public/')
            ? null
            : AppLayout,
    withApp: (app) => <ThemeProvider>{app}</ThemeProvider>,
});

// The root view sets `lang` on the first page. A visit that returns to the same URL fires
// only `success`, and a step through the history only `navigate`.
for (const event of ['success', 'navigate'] as const) {
    router.on(event, ({ detail }) => {
        document.documentElement.lang = detail.page.props.locale;
    });
}

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}
