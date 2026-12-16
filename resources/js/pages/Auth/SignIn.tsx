// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { Head } from '@inertiajs/react';

import mark from '../../../../assets/brand/opencash-mark.svg';
import { LanguageSwitch } from '@/components/LanguageSwitch';
import { LoginForm } from '@/components/login-form';
import { useMessages } from '@/lang';

export default function SignIn() {
    const t = useMessages();

    return (
        <>
            <Head title={t.signIn.title} />
            <main className="flex min-h-svh flex-col items-center justify-center gap-6 bg-muted p-6 md:p-10">
                <div className="flex w-full max-w-sm flex-col gap-6">
                    <p className="flex items-center gap-2 self-center text-lg font-extrabold tracking-tight">
                        <img src={mark} alt="" className="size-8" />
                        OpenCash
                    </p>
                    <LoginForm />
                    <div className="self-center">
                        <LanguageSwitch />
                    </div>
                </div>
            </main>
        </>
    );
}
