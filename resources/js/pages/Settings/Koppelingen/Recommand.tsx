// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router, usePoll } from '@inertiajs/react';
import { TriangleAlertIcon } from 'lucide-react';
import { useEffect } from 'react';

import { Hint } from '@/components/hint';
import { Disconnect, type Integration, IntegrationPage } from '@/components/integration';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Field, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { useFormat, useMessages, validationMessage } from '@/lang';

/** The linked team and how fetching goes; no token reaches the page, the webhook only for the penningmeester. */
interface Details {
    team: string;
    connectedAt: string;
    /** The Peppol address the last fetched document came in on. */
    peppolId: string | null;
    fetchedAt: string | null;
    outcome: 'fetched' | 'refused_token' | 'unreachable' | 'unreadable' | 'refused' | null;
    /** Whether a fetch the penningmeester asked for waits or runs. */
    fetching: boolean;
    relink: boolean;
    /** Documents the reader refused, newest first. */
    refused: { id: number; sender: string | null; reason: string; fetchedAt: string }[];
    webhook: { url: string; secret: string } | null;
}

interface Props {
    integration: Integration;
    details: Details | null;
    canEdit: boolean;
}

const RECOMMAND = '/integrations/recommand';
const RECOMMAND_PRICING = 'https://recommand.eu/en/pricing';

// The Recommand page of Koppelingen: e-invoices received over Peppol on the vereniging's own team
// (docs/ARCHITECTURE.md 5.3). Only the penningmeester of an approved vereniging changes it.
export default function Recommand({ integration, details, canEdit }: Props) {
    const t = useMessages();
    const k = t.koppelingen;
    const r = k.recommand;
    const format = useFormat();
    const fetching = details?.fetching ?? false;
    // Reload the details while a fetch runs, so its outcome appears without a refresh.
    const { start, stop } = usePoll(3000, { only: ['details', 'integration'] }, { autoStart: false });
    useEffect(() => {
        if (fetching) {
            start();
        } else {
            stop();
        }
        return stop;
    }, [fetching, start, stop]);
    const failed = details?.outcome ? r.failed[details.outcome] : undefined;

    return (
        <IntegrationPage
            integration={integration}
            canEdit={canEdit}
            line={details ? k.connectedTo(details.team, format.date(details.connectedAt)) : undefined}
            actions={
                details && (
                    <>
                        {details.relink ? (
                            <Button onClick={() => router.post(RECOMMAND)}>{r.relink}</Button>
                        ) : (
                            <Button
                                disabled={fetching}
                                onClick={() => router.post(`${RECOMMAND}/fetch`, {}, { preserveScroll: true })}
                            >
                                {r.fetch}
                            </Button>
                        )}
                        <Disconnect action={RECOMMAND} confirm={r.disconnectConfirm} />
                    </>
                )
            }
        >
            {details?.relink && (
                <Alert variant="destructive">
                    <TriangleAlertIcon />
                    <AlertDescription>{r.relinkWhy}</AlertDescription>
                </Alert>
            )}
            {failed && (
                <Alert variant="destructive">
                    <TriangleAlertIcon />
                    <AlertDescription>{failed}</AlertDescription>
                </Alert>
            )}
            {details && (
                <div className="flex flex-col gap-1 text-sm">
                    <p>{details.peppolId ? r.peppolId(details.peppolId) : r.noPeppolId}</p>
                    {fetching ? (
                        <p role="status" className="text-muted-foreground">
                            {r.fetchingNow}
                        </p>
                    ) : (
                        details.fetchedAt && (
                            <p className="text-muted-foreground">{r.fetchedAt(format.dateTime(details.fetchedAt))}</p>
                        )
                    )}
                </div>
            )}
            {details && details.refused.length > 0 && (
                <section aria-labelledby="recommand-refused" className="flex flex-col gap-2">
                    <h4 id="recommand-refused" className="text-sm font-medium">
                        {r.refused}
                    </h4>
                    <ul className="flex flex-col gap-1 text-sm">
                        {details.refused.map((document) => (
                            <li key={document.id} className="flex flex-wrap gap-x-2">
                                <span className="font-mono">{document.sender ?? r.unknownSender}</span>
                                <span className="text-muted-foreground">{format.date(document.fetchedAt)}</span>
                                <span>{validationMessage(t, document.reason)}</span>
                            </li>
                        ))}
                    </ul>
                </section>
            )}
            {details?.webhook && (
                <section aria-labelledby="recommand-webhook" className="flex max-w-xl flex-col gap-3">
                    <h4 id="recommand-webhook" className="flex items-center gap-1 text-sm font-medium">
                        {r.webhook}
                        <Hint text={r.webhookWhy} />
                    </h4>
                    <Field>
                        <FieldLabel htmlFor="recommand-webhook-url">{r.webhookUrl}</FieldLabel>
                        <Input id="recommand-webhook-url" readOnly className="font-mono" value={details.webhook.url} />
                    </Field>
                    <Field>
                        <FieldLabel htmlFor="recommand-webhook-secret">{r.webhookSecret}</FieldLabel>
                        <Input
                            id="recommand-webhook-secret"
                            readOnly
                            autoComplete="off"
                            spellCheck={false}
                            className="font-mono"
                            value={details.webhook.secret}
                        />
                    </Field>
                </section>
            )}
            {integration.available && integration.eligible && (
                <p className="flex items-center gap-1 text-sm text-muted-foreground">
                    <span>
                        {r.pays}{' '}
                        <a
                            className="underline underline-offset-4"
                            href={RECOMMAND_PRICING}
                            target="_blank"
                            rel="noreferrer"
                        >
                            {r.pricing}
                        </a>
                    </span>
                    <Hint text={r.roleAddress} />
                </p>
            )}
        </IntegrationPage>
    );
}
