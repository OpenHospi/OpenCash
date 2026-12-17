// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Head } from '@inertiajs/react';

import { LanguageSwitch } from '@/components/LanguageSwitch';
import { useMessages } from '@/lang';

interface Props {
    /** The framework sends the message too; the page shows its own text per status. */
    error: { status: number; message: string };
}

export default function Error({ error }: Props) {
    const t = useMessages();
    const byStatus: Partial<Record<number, string>> = t.error.byStatus;
    const title = t.error.title(error.status);

    return (
        <>
            <Head title={title} />
            <main className="mx-auto flex min-h-screen max-w-xl flex-col justify-center gap-4 p-6">
                <h1 className="text-2xl font-bold">{title}</h1>
                <p>{byStatus[error.status] ?? t.error.other}</p>
                <LanguageSwitch />
            </main>
        </>
    );
}
