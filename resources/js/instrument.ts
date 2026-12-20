// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import * as Sentry from '@sentry/react';
import type { ErrorEvent } from '@sentry/react';

const dsn = import.meta.env.VITE_SENTRY_DSN;

// The feedback form takes the page's own tokens, which its shadow root inherits from the document.
const feedbackTheme = {
    foreground: 'var(--popover-foreground)',
    background: 'var(--popover)',
    accentForeground: 'var(--primary-foreground)',
    accentBackground: 'var(--primary)',
    errorColor: 'var(--destructive)',
    outline: '1px auto var(--ring)',
};

/**
 * Keeps an error's type and stack frames and drops its text: a message can quote the page or a
 * response, and a new production error opens a public GitHub issue with it.
 */
export function withoutText(event: ErrorEvent): ErrorEvent {
    for (const exception of event.exception?.values ?? []) {
        delete exception.value;
    }
    delete event.message;
    delete event.logentry;
    return event;
}

if (dsn && typeof window !== 'undefined') {
    Sentry.init({
        dsn,
        // Only the e2e build sets it: each page then reports to its own host, the site's or the app's.
        tunnel: import.meta.env.VITE_SENTRY_TUNNEL,
        environment: import.meta.env.MODE,
        // No user details, cookies, headers or bodies: ledger data stays out of Sentry.
        dataCollection: {
            userInfo: false,
            cookies: false,
            httpHeaders: false,
            httpBodies: [],
            urlQueryParams: false,
        },
        integrations: [
            Sentry.browserTracingIntegration(),
            // "Probleem melden" in the user menu opens the form (feedback.ts); no button of its own,
            // no name or e-mail field.
            Sentry.feedbackIntegration({
                autoInject: false,
                showBranding: false,
                showName: false,
                showEmail: false,
                themeLight: feedbackTheme,
                themeDark: feedbackTheme,
            }),
        ],
        // A breadcrumb holds console text and the labels of what was clicked, which can name people.
        maxBreadcrumbs: 0,
        beforeSend: withoutText,
        tracesSampleRate: import.meta.env.DEV ? 1.0 : 0.1,
        tracePropagationTargets: [/^\//],
    });
    // A report names its page without the query, which can hold a search term.
    Sentry.addEventProcessor((event) => {
        const feedback = event.contexts?.feedback;
        if (event.type === 'feedback' && feedback && typeof feedback.url === 'string') {
            feedback.url = feedback.url.split('?')[0];
        }
        return event;
    });
}
