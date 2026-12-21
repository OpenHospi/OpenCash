// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { AuthFrame } from '@/components/auth-frame';
import { type InvitationIssuer, InvitationIssuerButton } from '@/components/invitation-issuer';
import { PasskeyCard } from '@/components/passkey-card';
import { useMessages } from '@/lang';
import { type CreationOptions, createPasskey } from '@/passkey';

/**
 * Enrols the first passkey of an invited user, after the invitation link confirmed the address, or
 * accepts the invitation through the vereniging's issuer.
 */
export default function Enrol({
    vereniging,
    options,
    issuer = null,
}: {
    vereniging: string;
    options: CreationOptions;
    issuer?: InvitationIssuer | null;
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
                ceremony={(signal) => createPasskey(options, signal)}
            />
            {issuer && <InvitationIssuerButton issuer={issuer} />}
        </AuthFrame>
    );
}
