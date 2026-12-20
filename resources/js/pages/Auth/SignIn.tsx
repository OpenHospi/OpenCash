// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link } from '@inertiajs/react';

import { AuthFrame } from '@/components/auth-frame';
import { LoginForm } from '@/components/login-form';
import { useMessages } from '@/lang';
import type { RequestOptions } from '@/passkey';
import type { ListedVereniging } from '@/components/vereniging-picker';

/**
 * Asks for the e-mail address, offers the browser's passkeys in its autofill, and the vereniging this
 * browser signed in to last.
 */
export default function SignIn({ options, last }: { options: RequestOptions; last: ListedVereniging | null }) {
    const t = useMessages();

    return (
        <AuthFrame title={t.signIn.title}>
            <LoginForm options={options} last={last} />
            <Link href="/recovery" className="self-center text-sm underline underline-offset-4">
                {t.passkey.lost}
            </Link>
        </AuthFrame>
    );
}
