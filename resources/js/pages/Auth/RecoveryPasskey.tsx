// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { AuthFrame } from '@/components/auth-frame';
import { PasskeyCard } from '@/components/passkey-card';
import { useMessages } from '@/lang';
import { type CreationOptions, createPasskey } from '@/passkey';

/** Creates the new passkey of an account whose recovery passed both codes. */
export default function RecoveryPasskey({ vereniging, options }: { vereniging: string; options: CreationOptions }) {
    const t = useMessages();

    return (
        <AuthFrame title={t.recover.passkeyTitle}>
            <PasskeyCard
                title={t.recover.passkeyTitle}
                description={t.enrol.description(vereniging)}
                button={t.enrol.button}
                cancelled={t.enrol.cancelled}
                action="/recovery/passkey"
                ceremony={(signal) => createPasskey(options, signal)}
            />
        </AuthFrame>
    );
}
