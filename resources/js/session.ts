// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router } from '@inertiajs/react';

/** What one tab tells the others: the session ended, or a page renewed it for `endsIn` seconds. */
export type SessionNews = { kind: 'ended' } | { kind: 'renewed'; endsIn: number };

const name = 'opencash-session';
// A page hears its own tab's channels too, so each message names the tab that sent it.
const tab = crypto.randomUUID();

/**
 * Tells the other tabs of this browser what happened to the session, over a BroadcastChannel, or
 * through a storage event where the browser has none.
 */
export function announce(news: SessionNews) {
    if (typeof BroadcastChannel === 'function') {
        const channel = new BroadcastChannel(name);
        channel.postMessage({ ...news, tab });
        channel.close();
    } else {
        // The storage event fires only when the value changes, so each message carries its moment.
        localStorage.setItem(name, JSON.stringify({ ...news, tab, at: Date.now() }));
        localStorage.removeItem(name);
    }
}

/** Calls `hear` with every message another tab announces, until the returned function stops it. */
export function listen(hear: (news: SessionNews) => void) {
    const heard = (news: SessionNews & { tab: string }) => news.tab !== tab && hear(news);
    if (typeof BroadcastChannel === 'function') {
        const channel = new BroadcastChannel(name);
        channel.onmessage = (event: MessageEvent<SessionNews & { tab: string }>) => heard(event.data);
        return () => channel.close();
    }
    const onStorage = (event: StorageEvent) => {
        if (event.key === name && event.newValue) {
            heard(JSON.parse(event.newValue) as SessionNews & { tab: string });
        }
    };
    window.addEventListener('storage', onStorage);
    return () => window.removeEventListener('storage', onStorage);
}

/**
 * Leaves a page whose session ended for the sign-in page: Inertia forgets the pages in the history
 * and a full load drops everything the page held.
 */
export function leave() {
    router.clearHistory();
    window.location.replace('/sign-in');
}

/** Ends the session at `url` (this one, or every one) and tells the other tabs once it is over. */
export function signOut(url: '/sign-in' | '/sessions') {
    router.delete(url, { onSuccess: () => announce({ kind: 'ended' }) });
}

/** Asks the server whether the session is still signed in; an unanswered question counts as yes. */
export async function signedIn() {
    try {
        const response = await fetch('/session', { headers: { Accept: 'application/json' } });
        return response.status !== 401;
    } catch {
        // NOTE: an offline browser cannot tell; the next focus or the timer asks again.
        return true;
    }
}
