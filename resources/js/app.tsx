// SPDX-FileCopyrightText: Laravel Holdings Inc.
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import './instrument';
import '../css/app.css';
import { CSPProvider } from '@base-ui/react/csp-provider';
import { createInertiaApp, router, type ResolvedComponent } from '@inertiajs/react';

import { ThemeProvider } from '@/components/theme-provider';
import { loadMessages, locales } from '@/lang';
import { holdsPasskeyChallenge } from '@/passkey';

import type { AppLayout as Frame } from './layouts/AppLayout';

// The public site, the error page, the sign-in pages and the admin dashboard stand outside the app.
const inApp = (name: string) =>
    !(
        name.startsWith('Site/') ||
        name === 'Error' ||
        name.startsWith('Auth/') ||
        name.startsWith('Admin/') ||
        name.startsWith('Fixtures/Public/')
    );

// Loaded in `resolve` with the first page of the app, so the public site does not carry the frame
// and the SSR server, whose renderToString cannot wait for a lazy component, renders it whole.
let AppLayout: typeof Frame | undefined;
const loadAppLayout = async () => {
    AppLayout ??= (await import('./layouts/AppLayout')).AppLayout;
};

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
    resolve: async (name, page) => {
        const component = pages[`./pages/${name}.tsx`];
        if (!component) {
            throw new Error(`Page not found: ${name}`);
        }
        // Without a page to read the language from, both are loaded.
        const languages = page ? [page.props.locale] : locales.map(({ code }) => code);
        const [module] = await Promise.all([
            component(),
            ...languages.map(loadMessages),
            inApp(name) ? loadAppLayout() : null,
        ]);
        return module.default;
    },
    layout: (name) => (inApp(name) ? AppLayout : null),
    // Only the first page renders on the server, so its nonce is the one the inline scripts need.
    withApp: (app, { page }) => (
        <CSPProvider nonce={page.props.cspNonce ?? undefined}>
            <ThemeProvider>{app}</ThemeProvider>
        </CSPProvider>
    ),
});

// The root view sets `lang` on the first page. A visit that returns to the same URL fires
// only `success`, and a step through the history only `navigate`.
for (const event of ['success', 'navigate'] as const) {
    router.on(event, ({ detail }) => {
        document.documentElement.lang = detail.page.props.locale;
    });
}

// A passkey challenge answers once and the server keeps the last one it made, so a page the history
// restores asks the server for its challenges again; the signup visits each of its steps anew itself.
router.on('navigate', ({ detail }) => {
    if (
        detail.type === 'history' &&
        detail.page.component !== 'Auth/Signup' &&
        holdsPasskeyChallenge(detail.page.props)
    ) {
        router.reload();
    }
});

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}
