// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, usePage } from '@inertiajs/react';

import { AuthFrame } from '@/components/auth-frame';
import { PasskeyCard } from '@/components/passkey-card';
import { useMessages } from '@/lang';
import { forgetUnknownPasskey, getPasskey, type RequestOptions } from '@/passkey';

/**
 * Asks for a passkey: of one vereniging behind its own link, of any after the e-mail page, or of the
 * invited account to accept an invitation, which posts to the invitation link as `action`, or of a
 * role holder as the second factor after a sign-in through the issuer.
 */
export default function Passkey({
    vereniging,
    recovery = null,
    options,
    action = '/sign-in/passkey',
}: {
    vereniging: string | null;
    recovery?: string | null;
    options: RequestOptions;
    action?: string;
}) {
    const t = useMessages();
    const refused = usePage().flash.secondFactor === 'refused';

    return (
        <AuthFrame title={t.passkey.title}>
            <PasskeyCard
                title={t.passkey.title}
                description={vereniging ? t.passkey.vereniging(vereniging) : undefined}
                button={t.passkey.retry}
                cancelled={t.passkey.cancelled}
                action={action}
                ceremony={(signal) => getPasskey(options, { signal })}
                onError={(errors, answer) => forgetUnknownPasskey(errors, options, answer)}
                automatic
                refused={refused}
            />
            <div className="flex flex-wrap justify-center gap-x-6 gap-y-2 text-sm">
                <Link href="/sign-in" className="underline underline-offset-4">
                    {t.passkey.other}
                </Link>
                {recovery && (
                    <Link href={recovery} className="underline underline-offset-4">
                        {t.passkey.lost}
                    </Link>
                )}
            </div>
        </AuthFrame>
    );
}
