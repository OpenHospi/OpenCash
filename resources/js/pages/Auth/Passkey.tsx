// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link } from '@inertiajs/react';

import { AuthFrame } from '@/components/auth-frame';
import { PasskeyCard } from '@/components/passkey-card';
import { useMessages } from '@/lang';
import { getPasskey, type RequestOptions } from '@/passkey';

/**
 * Asks for a passkey: of one vereniging behind its own link, of any after the e-mail page, or of the
 * invited account to accept an invitation, which posts to the invitation link as `action`.
 */
export default function Passkey({
    vereniging,
    options,
    action = '/sign-in/passkey',
}: {
    vereniging: string | null;
    options: RequestOptions;
    action?: string;
}) {
    const t = useMessages();

    return (
        <AuthFrame title={t.passkey.title}>
            <PasskeyCard
                title={t.passkey.title}
                description={vereniging ? t.passkey.vereniging(vereniging) : undefined}
                button={t.passkey.retry}
                cancelled={t.passkey.cancelled}
                action={action}
                ceremony={(signal) => getPasskey(options, { signal })}
                automatic
            />
            <Link href="/sign-in" className="self-center text-sm underline underline-offset-4">
                {t.passkey.other}
            </Link>
        </AuthFrame>
    );
}
