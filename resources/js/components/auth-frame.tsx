// SPDX-FileCopyrightText: shadcn
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only AND MIT

import { Head } from '@inertiajs/react';
import type { ReactNode } from 'react';

import mark from '../../../assets/brand/opencash-mark.svg';
import { LanguageSwitch } from '@/components/LanguageSwitch';

/** Frames a sign-in page as shadcn/ui block login-03: the mark, one card and the language switch. */
export function AuthFrame({ title, children }: { title: string; children: ReactNode }) {
    return (
        <>
            <Head title={title} />
            <main className="flex min-h-svh flex-col items-center justify-center gap-6 bg-muted p-6 md:p-10">
                <div className="flex w-full max-w-sm flex-col gap-6">
                    <p className="flex items-center gap-2 self-center text-lg font-extrabold tracking-tight">
                        <img src={mark} alt="" className="size-8" />
                        OpenCash
                    </p>
                    {children}
                    <div className="self-center">
                        <LanguageSwitch />
                    </div>
                </div>
            </main>
        </>
    );
}
