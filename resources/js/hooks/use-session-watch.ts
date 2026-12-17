// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { usePage } from '@inertiajs/react';
import { useEffect, useRef } from 'react';

import { announce, leave, listen, signedIn } from '@/session';

/**
 * Sends a signed-in page to the sign-in page as soon as its session ends: when another tab signs
 * out, when the page comes back into view after the session ended elsewhere, and when the time the
 * server gave runs out while nobody uses any tab.
 */
// NOTE: ASVS 5.0 7.4.1 and 7.3.1: an ended session shows nothing more. The client keeps no timeout
// of its own: each page brings the seconds left, and every tab passes them on to the others.
export function useSessionWatch() {
    const { props } = usePage();
    const arm = useRef<(seconds: number) => void>(() => undefined);

    useEffect(() => {
        let timer: number | undefined;
        let asking = false;
        const check = async () => {
            if (asking) return;
            asking = true;
            const alive = await signedIn();
            asking = false;
            if (!alive) {
                announce({ kind: 'ended' });
                leave();
            }
        };
        // A second past the end, so the server's own clock has passed it too.
        arm.current = (seconds) => {
            window.clearTimeout(timer);
            timer = window.setTimeout(() => void check(), (seconds + 1) * 1000);
        };
        const onVisible = () => document.visibilityState === 'visible' && void check();
        const stop = listen((news) => (news.kind === 'ended' ? leave() : arm.current(news.endsIn)));
        document.addEventListener('visibilitychange', onVisible);
        window.addEventListener('focus', onVisible);

        return () => {
            stop();
            window.clearTimeout(timer);
            document.removeEventListener('visibilitychange', onVisible);
            window.removeEventListener('focus', onVisible);
        };
    }, []);

    // Every response from the server renewed the session, so each page passes its time on.
    useEffect(() => {
        if (props.sessionEndsIn === null) return;
        arm.current(props.sessionEndsIn);
        announce({ kind: 'renewed', endsIn: props.sessionEndsIn });
    }, [props]);
}
