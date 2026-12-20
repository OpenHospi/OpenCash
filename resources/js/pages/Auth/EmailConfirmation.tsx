// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import { AuthFrame } from '@/components/auth-frame';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardFooter, CardHeader, CardTitle } from '@/components/ui/card';
import { useMessages, validationMessage } from '@/lang';

interface Props {
    /** The address that waits; null once it is confirmed. */
    email: string | null;
    /** The signed link the button posts to; null once the address is confirmed. */
    action: string | null;
}

/** Confirms a new e-mail address from the link sent to it, with a click so a mail scanner changes nothing. */
export default function EmailConfirmation({ email, action }: Props) {
    const t = useMessages();
    const m = t.myAccount;
    const { errors } = usePage<{ errors: Record<string, string> }>().props;
    const [busy, setBusy] = useState(false);
    const done = email === null || action === null;
    const title = done ? m.emailConfirmedTitle : m.emailConfirmTitle;

    return (
        <AuthFrame title={title}>
            <Card>
                <CardHeader className="text-center">
                    <CardTitle className="text-xl">
                        <h1>{title}</h1>
                    </CardTitle>
                </CardHeader>
                <CardContent className="flex flex-col gap-4">
                    <p className="text-center">{done ? m.emailConfirmedLine : m.emailConfirmLine(email)}</p>
                    <div role="alert" aria-live="assertive" className="empty:hidden">
                        {errors.email && (
                            <Alert variant="destructive">
                                <AlertDescription>{validationMessage(t, errors.email)}</AlertDescription>
                            </Alert>
                        )}
                    </div>
                </CardContent>
                <CardFooter>
                    {done ? (
                        <Button className="w-full" render={<Link href="/home" />}>
                            {m.toOpenCash}
                        </Button>
                    ) : (
                        <Button
                            className="w-full"
                            disabled={busy}
                            onClick={() => {
                                setBusy(true);
                                router.post(action, {}, { onFinish: () => setBusy(false) });
                            }}
                        >
                            {m.emailConfirm}
                        </Button>
                    )}
                </CardFooter>
            </Card>
        </AuthFrame>
    );
}
