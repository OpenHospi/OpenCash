// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { AuthFrame } from '@/components/auth-frame';
import { PasskeyCard } from '@/components/passkey-card';
import { useMessages } from '@/lang';
import { type CreationOptions, createPasskey } from '@/passkey';

/** Creates the new passkey of an account whose recovery passed both codes. */
export default function RecoveryPasskey({
    vereniging,
    slug,
    options,
}: {
    vereniging: string;
    slug: string;
    options: CreationOptions;
}) {
    const t = useMessages();

    return (
        <AuthFrame title={t.recover.passkeyTitle}>
            <PasskeyCard
                title={t.recover.passkeyTitle}
                description={t.enrol.description(vereniging)}
                button={t.enrol.button}
                cancelled={t.enrol.cancelled}
                action={`/v/${slug}/recovery/passkey`}
                ceremony={() => createPasskey(options)}
            />
        </AuthFrame>
    );
}
