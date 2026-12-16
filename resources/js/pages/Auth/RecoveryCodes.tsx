// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { router, usePage } from '@inertiajs/react';
import { CheckIcon, CopyIcon, DownloadIcon } from 'lucide-react';
import { useId, useState } from 'react';

import { AuthFrame } from '@/components/auth-frame';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from '@/components/ui/card';
import { useMessages } from '@/lang';
import { recoveryCodesFile } from '@/recovery-codes';

type Kept = 'downloaded' | 'copied' | 'copyFailed' | null;

/** Shows the recovery codes of a new passkey, the one time the server sends them, until the user keeps them. */
export default function RecoveryCodes({ codes, vereniging }: { codes: string[]; vereniging: string }) {
    const t = useMessages();
    const { locale } = usePage().props;
    const listId = useId();
    const whyId = useId();
    const [kept, setKept] = useState<Kept>(null);
    const canContinue = kept === 'downloaded' || kept === 'copied';
    // Groups of five characters read back more easily; the code is the same without the spaces.
    const shown = codes.map((code) => code.match(/.{1,5}/g)?.join(' ') ?? code);

    function download() {
        // The file is made here, so the codes never travel over the network a second time.
        const file = recoveryCodesFile(t, locale, vereniging, codes, new Date());
        const url = URL.createObjectURL(new Blob([file.text], { type: 'text/plain;charset=utf-8' }));
        const link = document.createElement('a');
        link.href = url;
        link.download = file.name;
        link.click();
        URL.revokeObjectURL(url);
        setKept('downloaded');
    }

    async function copy() {
        try {
            await navigator.clipboard.writeText(codes.join('\n'));
            setKept('copied');
        } catch {
            setKept((previous) => (previous === 'downloaded' ? previous : 'copyFailed'));
        }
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
                <CardFooter className="flex flex-col gap-3">
                    <div className="grid w-full gap-2 sm:grid-cols-2">
                        <Button type="button" variant="outline" onClick={download} aria-controls={listId}>
                            {kept === 'downloaded' ? (
                                <CheckIcon aria-hidden="true" />
                            ) : (
                                <DownloadIcon aria-hidden="true" />
                            )}
                            {t.recoveryCodes.download}
                        </Button>
                        <Button type="button" variant="outline" onClick={copy} aria-controls={listId}>
                            {kept === 'copied' ? <CheckIcon aria-hidden="true" /> : <CopyIcon aria-hidden="true" />}
                            {t.recoveryCodes.copy}
                        </Button>
                    </div>
                    <p role="status" className="min-h-5 text-center text-sm">
                        {kept && t.recoveryCodes[kept]}
                    </p>
                    <p id={whyId} className="text-center text-sm text-muted-foreground">
                        {t.recoveryCodes.why}
                    </p>
                    <Button
                        type="button"
                        className="w-full aria-disabled:cursor-not-allowed aria-disabled:opacity-50"
                        disabled={!canContinue}
                        focusableWhenDisabled
                        aria-describedby={whyId}
                        onClick={() => router.visit('/home')}
                    >
                        {t.recoveryCodes.next}
                    </Button>
                </CardFooter>
            </Card>
        </AuthFrame>
    );
}
