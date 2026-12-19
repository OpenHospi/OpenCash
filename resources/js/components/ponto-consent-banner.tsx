// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router } from '@inertiajs/react';
import { TriangleAlertIcon } from 'lucide-react';

import { Alert, AlertAction, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { useFormat, useMessages } from '@/lang';

/** A bank's consent for Ponto that ends within 14 days or ended, as the server reports it. */
export interface PontoConsent {
    endsAt: string | null;
    /** The linked account to renew at Ponto; `null` when only linking Ponto again renews it. */
    account: number | null;
    lapsed: boolean;
}

/** Warns that the bank's consent for Ponto ends or ended, with the button that renews it. */
export function PontoConsentBanner({ consent }: { consent: PontoConsent | null }) {
    const t = useMessages();
    const c = t.pontoConsent;
    const format = useFormat();
    if (!consent) {
        return null;
    }
    const renew = () =>
        router.post(
            consent.account === null
                ? '/integrations/ponto'
                : `/integrations/ponto/accounts/${consent.account}/reauthorization`,
        );

    return (
        <Alert variant={consent.lapsed ? 'destructive' : 'default'}>
            <TriangleAlertIcon />
            <AlertTitle>{consent.lapsed ? c.lapsedTitle : c.endingTitle}</AlertTitle>
            <AlertDescription>
                {consent.lapsed || consent.endsAt === null ? c.lapsed : c.ending(format.date(consent.endsAt))}
            </AlertDescription>
            <AlertAction>
                <Button size="sm" onClick={renew}>
                    {c.renew}
                </Button>
            </AlertAction>
        </Alert>
    );
}
