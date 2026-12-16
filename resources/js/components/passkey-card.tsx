// SPDX-FileCopyrightText: shadcn
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only AND MIT

import type { RequestPayload } from '@inertiajs/core';
import { router, usePage } from '@inertiajs/react';
import { FingerprintIcon } from 'lucide-react';
import { type ReactNode, useState } from 'react';

import { Alert, AlertDescription } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { useMessages, validationMessage } from '@/lang';
import { passkeysSupported } from '@/passkey';

/**
 * Shows a passkey step as a login-03 card: one button that runs the WebAuthn ceremony and posts its
 * answer to `action`, and the reason when it failed.
 */
export function PasskeyCard({
    title,
    description,
    button,
    cancelled,
    action,
    ceremony,
    children,
}: {
    title: string;
    description: string;
    button: string;
    cancelled: string;
    action: string;
    ceremony: () => Promise<RequestPayload>;
    children?: ReactNode;
}) {
    const t = useMessages();
    const { errors } = usePage<{ errors: Record<string, string> }>().props;
    const [failure, setFailure] = useState<string | null>(null);
    const [busy, setBusy] = useState(false);
    const supported = passkeysSupported();
    const message = !supported
        ? t.passkey.unsupported
        : (failure ?? (errors.credential ? validationMessage(t, errors.credential) : null));

    async function run() {
        setBusy(true);
        setFailure(null);
        try {
            const answer = await ceremony();
            router.post(action, answer, { onFinish: () => setBusy(false) });
        } catch {
            setFailure(cancelled);
            setBusy(false);
        }
    }

    return (
        <Card>
            <CardHeader className="text-center">
                <CardTitle className="text-xl">
                    <h1>{title}</h1>
                </CardTitle>
                <CardDescription>{description}</CardDescription>
            </CardHeader>
            <CardContent className="flex flex-col gap-4">
                {children}
                <Button type="button" onClick={run} disabled={busy || !supported}>
                    <FingerprintIcon aria-hidden="true" />
                    {button}
                </Button>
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
