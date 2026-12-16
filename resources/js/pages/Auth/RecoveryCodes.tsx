// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { Link } from '@inertiajs/react';
import { CheckIcon, CopyIcon } from 'lucide-react';
import { useId, useState } from 'react';

import { AuthFrame } from '@/components/auth-frame';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from '@/components/ui/card';
import { useMessages } from '@/lang';

/** Shows the recovery codes of a new passkey, the one time the server sends them. */
export default function RecoveryCodes({ codes }: { codes: string[] }) {
    const t = useMessages();
    const listId = useId();
    const [copied, setCopied] = useState(false);
    // Groups of five characters read back more easily; the code is the same without the spaces.
    const shown = codes.map((code) => code.match(/.{1,5}/g)?.join(' ') ?? code);

    async function copy() {
        await navigator.clipboard.writeText(codes.join('\n'));
        setCopied(true);
    }

    return (
        <AuthFrame title={t.recoveryCodes.title}>
            <Card>
                <CardHeader className="text-center">
                    <CardTitle className="text-xl">
                        <h1>{t.recoveryCodes.title}</h1>
                    </CardTitle>
                    <CardDescription>{t.recoveryCodes.description}</CardDescription>
                </CardHeader>
                <CardContent>
                    <ol
                        aria-label={t.recoveryCodes.list}
                        id={listId}
                        className="grid gap-1 rounded-md bg-muted p-4 text-center font-mono text-sm tabular-nums"
                    >
                        {shown.map((code) => (
                            <li key={code}>{code}</li>
                        ))}
                    </ol>
                </CardContent>
                <CardFooter className="flex flex-col gap-2">
                    <Button type="button" variant="outline" className="w-full" onClick={copy} aria-controls={listId}>
                        {copied ? <CheckIcon aria-hidden="true" /> : <CopyIcon aria-hidden="true" />}
                        <span aria-live="polite">{copied ? t.recoveryCodes.copied : t.recoveryCodes.copy}</span>
                    </Button>
                    <Button className="w-full" render={<Link href="/home" />}>
                        {t.recoveryCodes.next}
                    </Button>
                </CardFooter>
            </Card>
        </AuthFrame>
    );
}
