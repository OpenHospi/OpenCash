// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { Link } from '@inertiajs/react';

import { AuthFrame } from '@/components/auth-frame';
import { PasskeyCard } from '@/components/passkey-card';
import { useMessages } from '@/lang';
import { getPasskey } from '@/passkey';

/** Asks for a passkey: of one vereniging behind its own link, or of any after the e-mail page. */
export default function Passkey({
    vereniging,
    options,
}: {
    vereniging: string | null;
    options: { publicKey: PublicKeyCredentialRequestOptionsJSON };
}) {
    const t = useMessages();

    return (
        <AuthFrame title={t.passkey.title}>
            <PasskeyCard
                title={t.passkey.title}
                description={vereniging ? t.passkey.vereniging(vereniging) : undefined}
                button={t.passkey.retry}
                cancelled={t.passkey.cancelled}
                action="/sign-in/passkey"
                ceremony={(signal) => getPasskey(options, { signal })}
                automatic
            />
            <Link href="/sign-in" className="self-center text-sm underline underline-offset-4">
                {t.passkey.other}
            </Link>
        </AuthFrame>
    );
}
