// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import * as Sentry from '@sentry/react';

import type { Messages } from '@/lang/nl';

/** The root attribute that masks the page (resources/css/app.css, "Masked for a report"). */
const MASKED = 'data-masked';

/** Whether this page can send a report: only a build with a Sentry DSN has the feedback form. */
export function canReport() {
    return Sentry.getFeedback() !== undefined;
}

/**
 * Opens Sentry's feedback form in the page's language. The page masks itself before the form
 * shows, so a screenshot holds only what is marked `data-feedback-safe`, and unmasks once the form
 * is gone. The report carries the id of the last error this page sent, never a name or address.
 */
export async function reportProblem({ hint, ...texts }: Messages['feedback']) {
    const feedback = Sentry.getFeedback();
    if (!feedback) return;
    const root = document.documentElement;
    const unmask = () => {
        root.removeAttribute(MASKED);
        form.removeFromDom();
    };
    feedback.setTheme(root.classList.contains('dark') ? 'dark' : 'light');
    const form = await feedback.createForm({
        ...texts,
        tags: { last_event_id: Sentry.lastEventId() ?? 'none' },
        onFormOpen: () => {
            root.setAttribute(MASKED, '');
            addHint(form.el as HTMLElement, hint);
        },
        onFormClose: unmask,
        onSubmitSuccess: unmask,
    });
    form.appendToDom();
    form.open();
}

/** Puts the hint under the message field, which Sentry's form has no option for. */
function addHint(dialog: HTMLElement, text: string) {
    const message = dialog.querySelector('textarea');
    if (!message) return;
    const hint = document.createElement('span');
    hint.id = 'message-hint';
    hint.className = 'form__label__text';
    hint.style.fontWeight = 'normal';
    hint.style.opacity = '0.8';
    hint.textContent = text;
    message.after(hint);
    message.setAttribute('aria-describedby', hint.id);
}
