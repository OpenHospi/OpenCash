// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import type { ReactNode } from 'react';

import { useMessages } from '@/lang';

interface Props {
    tone: 'info' | 'success' | 'error';
    children: ReactNode;
}

const icons = {
    info: <path d="M10 9v5M10 6v.01" />,
    success: <path d="M6 10l3 3 5-6" />,
    error: <path d="M7 7l6 6M13 7l-6 6" />,
};

/**
 * Shows a message in the page with an icon and a spoken label, so its tone never rests on colour
 * (WCAG 2.2 SC 1.4.1); an error is announced at once, the others politely.
 */
export function Message({ tone, children }: Props) {
    const t = useMessages();

    return (
        <div
            role={tone === 'error' ? 'alert' : 'status'}
            className={`flex gap-3 rounded-md border border-l-8 bg-surface p-3 ${tone === 'error' ? 'border-l-accent' : 'border-l-primary'}`}
        >
            <svg aria-hidden="true" viewBox="0 0 20 20" className="size-5 shrink-0">
                <circle cx="10" cy="10" r="9" fill="none" stroke="currentColor" strokeWidth="2" />
                <g fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round">
                    {icons[tone]}
                </g>
            </svg>
            <p>
                <span className="sr-only">{t.message[tone]} </span>
                {children}
            </p>
        </div>
    );
}
