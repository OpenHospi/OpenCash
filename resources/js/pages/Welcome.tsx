// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { Head } from '@inertiajs/react';

import { LanguageSwitch } from '@/components/LanguageSwitch';
import { useMessages } from '@/lang';

export default function Welcome() {
    const t = useMessages();

    return (
        <>
            <Head title="OpenCash" />
            <main className="mx-auto flex min-h-screen max-w-xl flex-col justify-center gap-4 p-6">
                <h1 className="text-3xl font-extrabold">OpenCash</h1>
                <p>{t.welcome.tagline}</p>
                <p>{t.welcome.motto}</p>
                <LanguageSwitch />
            </main>
        </>
    );
}
