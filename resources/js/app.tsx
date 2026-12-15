// SPDX-FileCopyrightText: Laravel Holdings Inc.
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only AND MIT

import './instrument';
import '../css/app.css';
import { createInertiaApp, router } from '@inertiajs/react';

void createInertiaApp({
    serverHead: true,
    progress: {
        color: '#F53003',
    },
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
