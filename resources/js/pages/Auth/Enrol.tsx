// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { AuthFrame } from '@/components/auth-frame';
import { PasskeyCard } from '@/components/passkey-card';
import { useMessages } from '@/lang';
import { createPasskey } from '@/passkey';

/** Enrols the first passkey of an invited user, after the invitation link confirmed the address. */
export default function Enrol({
    vereniging,
    options,
}: {
    vereniging: string;
    options: { publicKey: PublicKeyCredentialCreationOptionsJSON };
}) {
    const t = useMessages();

    return (
        <AuthFrame title={t.enrol.title}>
            <PasskeyCard
                title={t.enrol.title}
                description={t.enrol.description(vereniging)}
                button={t.enrol.button}
                cancelled={t.enrol.cancelled}
                action="/passkeys"
                ceremony={() => createPasskey(options)}
            >
                <p className="text-center text-sm text-muted-foreground">{t.enrol.hint}</p>
            </PasskeyCard>
        </AuthFrame>
    );
}
