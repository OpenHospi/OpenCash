// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router } from '@inertiajs/react';
import { TriangleAlertIcon } from 'lucide-react';

import { Alert, AlertAction, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { useFormat, useMessages } from '@/lang';

/** Why the last read through Ponto stopped, when nothing on OpenCash's side renews it. */
export type PontoStopped = 'blocked' | 'unreachable' | 'unreadable' | 'foreign_currency' | 'refused';

/**
 * The state of Ponto for whoever may act on it, as the server reports it: a bank's consent that
 * ends within 14 days or ended, and why the last read stopped.
 */
export interface PontoConsent {
    endsAt: string | null;
    /** The linked account to renew at Ponto; `null` when only linking Ponto again renews it. */
    account: number | null;
    lapsed: boolean;
    stopped?: PontoStopped | null;
    /** When OpenCash last read every account through. */
    readAt?: string | null;
}

/** Warns that the bank's consent for Ponto ends or ended, or that reading stopped, with its action. */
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
    const stopped = consent.stopped;
    const since = consent.readAt ? c.since(format.date(consent.readAt)) : '';

    return (
        <>
            {(consent.lapsed || consent.endsAt !== null) && (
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
            )}
            {stopped && (
                <Alert variant={stopped === 'blocked' || stopped === 'foreign_currency' ? 'destructive' : 'default'}>
                    <TriangleAlertIcon />
                    <AlertTitle>{c.stoppedTitles[stopped]}</AlertTitle>
                    <AlertDescription>{`${c.stopped[stopped]}${since}`}</AlertDescription>
                </Alert>
            )}
        </>
    );
}
