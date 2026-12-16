// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { usePage } from '@inertiajs/react';
import { CheckIcon, CopyIcon, DownloadIcon } from 'lucide-react';
import { useId, useState } from 'react';

import { Button } from '@/components/ui/button';
import { useMessages } from '@/lang';
import { recoveryCodesFile } from '@/recovery-codes';

type Kept = 'downloaded' | 'copied' | 'copyFailed' | null;

/**
 * Lists the recovery codes with Downloaden and Kopiëren, and tells the caller once the user kept
 * them, so the step after it can wait for that. `whyId` names the line that says why they matter.
 */
export function RecoveryCodesList({
    codes,
    vereniging,
    whyId,
    onKept,
}: {
    codes: string[];
    vereniging: string | null;
    whyId: string;
    onKept: () => void;
}) {
    const t = useMessages();
    const { locale } = usePage().props;
    const listId = useId();
    const [kept, setKept] = useState<Kept>(null);
    // Groups of five characters read back more easily; the code is the same without the spaces.
    const shown = codes.map((code) => code.match(/.{1,5}/g)?.join(' ') ?? code);

    function keep(how: 'downloaded' | 'copied') {
        setKept(how);
        onKept();
    }

    function download() {
        // The file is made here, so the codes never travel over the network a second time.
        const file = recoveryCodesFile(t, locale, vereniging, codes, new Date());
        const url = URL.createObjectURL(new Blob([file.text], { type: 'text/plain;charset=utf-8' }));
        const link = document.createElement('a');
        link.href = url;
        link.download = file.name;
        link.click();
        URL.revokeObjectURL(url);
        keep('downloaded');
    }

    async function copy() {
        try {
            await navigator.clipboard.writeText(codes.join('\n'));
            keep('copied');
        } catch {
            setKept((previous) => (previous === 'downloaded' ? previous : 'copyFailed'));
        }
    }

    return (
        <div className="flex flex-col gap-3">
            <ol
                aria-label={t.recoveryCodes.list}
                id={listId}
                className="grid gap-1 rounded-md bg-muted p-4 text-center font-mono text-sm tabular-nums"
            >
                {shown.map((code) => (
                    <li key={code} className="whitespace-nowrap">
                        {code}
                    </li>
                ))}
            </ol>
            <div className="grid w-full gap-2 sm:grid-cols-2">
                <Button type="button" variant="outline" onClick={download} aria-controls={listId}>
                    {kept === 'downloaded' ? <CheckIcon aria-hidden="true" /> : <DownloadIcon aria-hidden="true" />}
                    {t.recoveryCodes.download}
                </Button>
                <Button type="button" variant="outline" onClick={copy} aria-controls={listId}>
                    {kept === 'copied' ? <CheckIcon aria-hidden="true" /> : <CopyIcon aria-hidden="true" />}
                    {t.recoveryCodes.copy}
                </Button>
            </div>
            <p role="status" className="text-center text-sm">
                {kept && t.recoveryCodes[kept]}
            </p>
            <p id={whyId} className="text-center text-sm text-muted-foreground">
                {t.recoveryCodes.why}
            </p>
        </div>
    );
}
