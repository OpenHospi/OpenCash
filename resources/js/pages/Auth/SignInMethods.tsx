// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link } from '@inertiajs/react';

import { AuthFrame } from '@/components/auth-frame';
import { PasskeyCard } from '@/components/passkey-card';
import { type ListedVereniging, VerenigingPicker } from '@/components/vereniging-picker';
import { useMessages } from '@/lang';
import { forgetUnknownPasskey, getPasskey, type RequestOptions } from '@/passkey';

/**
 * Offers a passkey or the vereniging's own sign-in, the same page for every e-mail address outside a
 * verified domain, with a link to account recovery.
 */
export default function SignInMethods({ options, last }: { options: RequestOptions; last: ListedVereniging | null }) {
    const t = useMessages();

    return (
        <AuthFrame title={t.signIn.title}>
            <PasskeyCard
                title={t.signIn.title}
                button={t.signIn.withPasskey}
                cancelled={t.passkey.cancelled}
                action="/sign-in/passkey"
                ceremony={(signal) => getPasskey(options, { signal })}
                onError={(errors, answer) => forgetUnknownPasskey(errors, options, answer)}
            >
                <VerenigingPicker last={last} />
            </PasskeyCard>
            <div className="flex flex-wrap justify-center gap-x-6 gap-y-2 text-sm">
                <Link href="/sign-in" className="underline underline-offset-4">
                    {t.passkey.other}
                </Link>
                <Link href="/recovery" className="underline underline-offset-4">
                    {t.passkey.lost}
                </Link>
            </div>
        </AuthFrame>
    );
}
