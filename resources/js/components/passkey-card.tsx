// SPDX-FileCopyrightText: shadcn
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import type { RequestPayload } from '@inertiajs/core';
import { router, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

import { PasskeyIcon } from '@/components/passkey-icon';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { useMessages, validationMessage } from '@/lang';
import { failureMessage, usePasskeyCeremony, usePasskeysSupported } from '@/passkey';

/**
 * Shows a passkey step as a login-03 card: one button that runs the WebAuthn ceremony and posts its
 * answer to `action`, and the reason when it failed.
 */
// NOTE: WebAuthn Level 3, 5.1.3: create() needs the click's transient activation, and Safari asks
// the same of get() (https://webkit.org/blog/11312/meet-face-id-and-touch-id-for-the-web/), so a
// ceremony starts only from the button.
export function PasskeyCard({
    title,
    description,
    button,
    cancelled,
    action,
    ceremony,
    onError,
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
    /** The server refused the last answer with a redirect, which carries no validation error. */
    refused?: boolean;
    /** Other ways to go on, below the button. */
    children?: ReactNode;
}) {
    const t = useMessages();
    const { errors } = usePage<{ errors: Record<string, string> }>().props;
    const refusal = errors.credential ?? (refused ? 'passkey' : undefined);
    const { busy, failure, run } = usePasskeyCeremony();
    const supported = usePasskeysSupported();
    const message =
        supported === false
            ? t.passkey.unsupported
            : failure
              ? failureMessage(t, failure, cancelled)
              : refusal
                ? validationMessage(t, refusal)
                : null;

    return (
        <Card>
            <CardHeader className="text-center">
                <CardTitle className="text-xl">
                    <h1>{title}</h1>
                </CardTitle>
                {description && <CardDescription>{description}</CardDescription>}
            </CardHeader>
            <CardContent className="flex flex-col gap-4">
                <Button
                    type="button"
                    onClick={() =>
                        run(ceremony, (answer, done) =>
                            router.post(action, answer, {
                                onError: (errors) => onError?.(errors, answer),
                                onFinish: done,
                            }),
                        )
                    }
                    disabled={busy || supported !== true}
                    aria-busy={supported === undefined || busy}
                >
                    <PasskeyIcon supported={supported} />
                    {button}
                </Button>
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
