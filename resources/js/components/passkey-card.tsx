// SPDX-FileCopyrightText: shadcn
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import type { RequestPayload } from '@inertiajs/core';
import { router, usePage } from '@inertiajs/react';
import { FingerprintIcon } from 'lucide-react';
import { type ReactNode, useEffect, useRef, useState } from 'react';

import { Alert, AlertDescription } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { useMessages, validationMessage } from '@/lang';
import { usePasskeysSupported } from '@/passkey';

/**
 * Shows a passkey step as a login-03 card: one button that runs the WebAuthn ceremony and posts its
 * answer to `action`, and the reason when it failed.
 *
 * `automatic` runs the ceremony once when the page opens and shows the button only after it failed:
 * the browser refused a call without a user gesture (Safari may), the user cancelled, or it timed out.
 */
export function PasskeyCard({
    title,
    description,
    button,
    cancelled,
    action,
    ceremony,
    onError,
    automatic = false,
    refused = false,
    children,
}: {
    title: string;
    description?: string;
    button: string;
    cancelled: string;
    action: string;
    ceremony: (signal: AbortSignal) => Promise<RequestPayload>;
    /** Runs with the server's refusal of an answer, and the answer. */
    onError?: (errors: Record<string, string>, answer: RequestPayload) => void;
    automatic?: boolean;
    /** The server refused the last answer with a redirect, which carries no validation error. */
    refused?: boolean;
    /** Other ways to go on, below the button. */
    children?: ReactNode;
}) {
    const t = useMessages();
    const { errors } = usePage<{ errors: Record<string, string> }>().props;
    const refusal = errors.credential ?? (refused ? 'passkey' : undefined);
    const [failed, setFailed] = useState(false);
    const [busy, setBusy] = useState(false);
    const buttonRef = useRef<HTMLButtonElement>(null);
    const supported = usePasskeysSupported();
    const message =
        supported === false
            ? t.passkey.unsupported
            : failed
              ? cancelled
              : refusal
                ? validationMessage(t, refusal)
                : null;
    const showButton = !automatic || (supported === true && message !== null);

    async function run(signal: AbortSignal) {
        setBusy(true);
        setFailed(false);
        try {
            const answer = await ceremony(signal);
            router.post(action, answer, {
                onError: (errors) => onError?.(errors, answer),
                onFinish: () => setBusy(false),
            });
        } catch {
            if (!signal.aborted) {
                setFailed(true);
                setBusy(false);
            }
        }
    }

    // Runs once when the page opens and the browser's support is known; a refused answer the
    // server sent back waits for the button.
    const [refusedOnOpen] = useState(refusal !== undefined);
    const startsAutomatically = automatic && supported === true && !refusedOnOpen;
    useEffect(() => {
        if (!startsAutomatically) {
            return;
        }
        const abort = new AbortController();
        void run(abort.signal);
        return () => abort.abort();
    }, [startsAutomatically]);

    // The button appears after a failed automatic attempt; focus goes to it, so Enter tries again.
    useEffect(() => {
        if (automatic && failed) {
            buttonRef.current?.focus();
        }
    }, [automatic, failed]);

    return (
        <Card>
            <CardHeader className="text-center">
                <CardTitle className="text-xl">
                    <h1>{title}</h1>
                </CardTitle>
                {description && <CardDescription>{description}</CardDescription>}
            </CardHeader>
            <CardContent className="flex flex-col gap-4">
                {showButton && (
                    <Button
                        ref={buttonRef}
                        type="button"
                        onClick={() => run(new AbortController().signal)}
                        disabled={busy || supported !== true}
                    >
                        <FingerprintIcon aria-hidden="true" />
                        {button}
                    </Button>
                )}
                {children}
                <div aria-live="polite">
                    {message && (
                        <Alert variant="destructive">
                            <AlertDescription>{message}</AlertDescription>
                        </Alert>
                    )}
                </div>
            </CardContent>
        </Card>
    );
}
