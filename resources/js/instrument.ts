// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import * as Sentry from '@sentry/react';

const dsn = import.meta.env.VITE_SENTRY_DSN;

if (dsn && typeof window !== 'undefined') {
    Sentry.init({
        dsn,
        environment: import.meta.env.MODE,
        // No user details, cookies, headers or bodies: ledger data stays out of Sentry.
        dataCollection: {
            userInfo: false,
            cookies: false,
            httpHeaders: false,
            httpBodies: [],
            urlQueryParams: false,
        },
        integrations: [Sentry.browserTracingIntegration()],
        tracesSampleRate: import.meta.env.DEV ? 1.0 : 0.1,
        tracePropagationTargets: [/^\//],
    });
}
