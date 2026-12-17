// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router } from '@inertiajs/react';
import { useId, useState } from 'react';

import { AuthFrame } from '@/components/auth-frame';
import { RecoveryCodesList } from '@/components/recovery-codes';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardFooter, CardHeader, CardTitle } from '@/components/ui/card';
import { useMessages } from '@/lang';

/** Shows the recovery codes of a new passkey, the one time the server sends them, until the user keeps them. */
export default function RecoveryCodes({ codes, vereniging }: { codes: string[]; vereniging: string }) {
    const t = useMessages();
    const whyId = useId();
    const [kept, setKept] = useState(false);

    return (
        <AuthFrame title={t.recoveryCodes.title}>
            <Card>
                <CardHeader className="text-center">
                    <CardTitle className="text-xl">
                        <h1>{t.recoveryCodes.title}</h1>
                    </CardTitle>
                </CardHeader>
                <CardContent>
                    <RecoveryCodesList
                        codes={codes}
                        vereniging={vereniging}
                        whyId={whyId}
                        onKept={() => setKept(true)}
                    />
                </CardContent>
                <CardFooter className="flex-col gap-3">
                    <p className="text-center text-sm text-muted-foreground">{t.recoveryCodes.second}</p>
                    <Button
                        type="button"
                        variant="outline"
                        className="w-full aria-disabled:cursor-not-allowed aria-disabled:opacity-50"
                        disabled={!kept}
                        focusableWhenDisabled
                        aria-describedby={whyId}
                        onClick={() => router.visit('/account/passkeys')}
                    >
                        {t.recoveryCodes.addSecond}
                    </Button>
                    <Button
                        type="button"
                        className="w-full aria-disabled:cursor-not-allowed aria-disabled:opacity-50"
                        disabled={!kept}
                        focusableWhenDisabled
                        aria-describedby={whyId}
                        onClick={() => router.visit('/home')}
                    >
                        {t.recoveryCodes.next}
                    </Button>
                </CardFooter>
            </Card>
        </AuthFrame>
    );
}
