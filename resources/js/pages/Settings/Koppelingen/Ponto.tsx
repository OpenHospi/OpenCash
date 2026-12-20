// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, router, usePoll } from '@inertiajs/react';
import { TriangleAlertIcon } from 'lucide-react';
import { useEffect, useState } from 'react';

import { BankLogo } from '@/components/bank-logo';
import { DatePicker } from '@/components/DatePicker';
import { HintBadge } from '@/components/hint';
import { Disconnect, type Integration, IntegrationPage } from '@/components/integration';
import { type PontoConsent, PontoConsentBanner } from '@/components/ponto-consent-banner';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import {
    Dialog,
    DialogContent,
    DialogDescription,
    DialogFooter,
    DialogHeader,
    DialogTitle,
    DialogTrigger,
} from '@/components/ui/dialog';
import { useFormat, useMessages, validationMessage } from '@/lang';
import { Form } from '@/lib/form';

/** The Ponto organisation and the accounts in its scope; no token or full IBAN reaches the page. */
interface Details {
    organization: string;
    connectedAt: string;
    readAt: string | null;
    /** Whether a read the penningmeester asked for waits or runs. */
    reading: boolean;
    reauthorize: boolean;
    accounts: {
        id: number;
        /** The bank code of a Dutch IBAN, for the bank's logo. */
        bankCode: string | null;
        label: string;
        currency: string;
        status: 'registered' | 'unregistered' | 'notEuro' | 'noIban';
        consentEndsAt: string | null;
        deprecated: boolean;
        startsOn: string | null;
    }[];
    /** The consent that ends within 14 days or ended, for someone who may renew it. */
    consent: PontoConsent | null;
}

interface Props {
    integration: Integration;
    details: Details | null;
    canEdit: boolean;
}

const PONTO = '/integrations/ponto';
const BANK_ACCOUNTS = '/settings/bankrekeningen';
const PONTO_PRICING = 'https://www.myponto.com/en/pricing';

// The Ponto page of Koppelingen: the bank accounts linked through Ponto Connect
// (docs/ARCHITECTURE.md 5.2). Only the penningmeester of an approved vereniging changes it.
export default function Ponto({ integration, details, canEdit }: Props) {
    const t = useMessages();
    const k = t.koppelingen;
    const p = k.ponto;
    const format = useFormat();
    const reading = details?.reading ?? false;
    // Reload the details while a read runs, so the accounts and lines appear without a refresh.
    const { start, stop } = usePoll(3000, { only: ['details', 'integration'] }, { autoStart: false });
    useEffect(() => {
        if (reading) {
            start();
        } else {
            stop();
        }
        return stop;
    }, [reading, start, stop]);

    return (
        <IntegrationPage
            integration={integration}
            canEdit={canEdit}
            line={details ? k.connectedTo(details.organization, format.date(details.connectedAt)) : undefined}
            actions={
                details && (
                    <>
                        {details.reauthorize ? (
                            !details.consent && <Button onClick={() => router.post(PONTO)}>{p.renew}</Button>
                        ) : (
                            <Button
                                disabled={reading}
                                onClick={() => router.post(`${PONTO}/read`, {}, { preserveScroll: true })}
                            >
                                {p.refresh}
                            </Button>
                        )}
                        <Disconnect action={PONTO} confirm={p.disconnectConfirm} />
                    </>
                )
            }
        >
            {/* The page states the last read time itself, so the banner leaves it out. */}
            <PontoConsentBanner consent={details?.consent ? { ...details.consent, readAt: null } : null} />
            {details?.reauthorize && !details.consent && (
                <Alert variant="destructive">
                    <TriangleAlertIcon />
                    <AlertDescription>{p.reauthorize}</AlertDescription>
                </Alert>
            )}
            {reading ? (
                <p role="status" className="text-sm text-muted-foreground">
                    {p.readingNow}
                </p>
            ) : (
                details?.readAt && (
                    <p className="text-sm text-muted-foreground">{p.readAt(format.dateTime(details.readAt))}</p>
                )
            )}
            {details &&
                (details.accounts.length === 0 ? (
                    <p className="text-sm">{p.noAccounts}</p>
                ) : (
                    <ul aria-label={p.accounts} className="flex flex-col gap-2 text-sm">
                        {details.accounts.map((account) => (
                            <li key={account.id} className="flex flex-wrap items-center gap-2">
                                <BankLogo code={account.bankCode} />
                                <span className="font-mono tabular-nums">
                                    {p.referenceTypes[account.label] ?? account.label}
                                </span>
                                {account.status === 'registered' && account.startsOn && (
                                    <StartsOn account={account.id} startsOn={account.startsOn} canEdit={canEdit} />
                                )}
                                {account.status === 'unregistered' &&
                                    (canEdit ? (
                                        <Link className="underline underline-offset-4" href={BANK_ACCOUNTS}>
                                            {p.addAtBankAccounts}
                                        </Link>
                                    ) : (
                                        <span className="text-muted-foreground">{p.notAtBankAccounts}</span>
                                    ))}
                                {account.status === 'notEuro' && (
                                    <HintBadge
                                        icon={TriangleAlertIcon}
                                        label={`${p.notEuro} (${account.currency})`}
                                        text={p.notEuroWhy}
                                    />
                                )}
                                {account.status === 'noIban' && (
                                    <HintBadge icon={TriangleAlertIcon} label={p.noIban} text={p.noIbanWhy} />
                                )}
                                {account.deprecated && <Badge variant="destructive">{p.deprecated}</Badge>}
                                {account.consentEndsAt && (
                                    <span className="text-muted-foreground">
                                        {p.consentEnds(format.date(account.consentEndsAt))}
                                    </span>
                                )}
                            </li>
                        ))}
                    </ul>
                ))}
            {integration.available && (
                <p className="text-sm text-muted-foreground">
                    {p.pays}{' '}
                    <a className="underline underline-offset-4" href={PONTO_PRICING} target="_blank" rel="noreferrer">
                        {p.pricing}
                    </a>
                </p>
            )}
        </IntegrationPage>
    );
}

/** "Ingelezen vanaf" a day, which the penningmeester may move; never into a closed boekjaar. */
function StartsOn({ account, startsOn, canEdit }: { account: number; startsOn: string; canEdit: boolean }) {
    const t = useMessages();
    const p = t.koppelingen.ponto;
    const format = useFormat();
    const [open, setOpen] = useState(false);

    return (
        <span className="flex items-center gap-2 text-muted-foreground">
            {p.readFrom(format.date(startsOn))}
            {canEdit && (
                <Dialog open={open} onOpenChange={setOpen}>
                    <DialogTrigger render={<Button variant="link" size="sm" className="h-auto p-0" />}>
                        {p.change}
                    </DialogTrigger>
                    <DialogContent>
                        <DialogHeader>
                            <DialogTitle>{p.startTitle}</DialogTitle>
                            <DialogDescription>{p.startWhy}</DialogDescription>
                        </DialogHeader>
                        <Form
                            action={`${PONTO}/accounts/${account}/start`}
                            method="put"
                            options={{ preserveScroll: true }}
                            onSuccess={() => setOpen(false)}
                            className="flex flex-col gap-4"
                        >
                            {({ errors, processing }) => (
                                <>
                                    <DatePicker
                                        name="starts_on"
                                        label={p.readFromLabel}
                                        defaultValue={startsOn}
                                        error={errors.starts_on && validationMessage(t, errors.starts_on)}
                                    />
                                    <DialogFooter>
                                        <Button type="submit" disabled={processing}>
                                            {t.common.save}
                                        </Button>
                                    </DialogFooter>
                                </>
                            )}
                        </Form>
                    </DialogContent>
                </Dialog>
            )}
        </span>
    );
}
