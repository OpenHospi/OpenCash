// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router } from '@inertiajs/react';

import { Connect, Disconnect, type Integration, IntegrationPage } from '@/components/integration';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { useFormat, useMessages } from '@/lang';

type SyncOutcome = 'synced' | 'expired' | 'refused' | 'no_financial_module' | 'unreachable' | 'too_long';

/** When the key was saved and how the last invoice sync ended; the key never reaches the page. */
interface Details {
    savedAt: string;
    syncOutcome: SyncOutcome | null;
    syncedAt: string | null;
    syncAttemptedAt: string | null;
    refused: { id: number | null; field: string }[];
    invoices: number;
}

interface Props {
    integration: Integration;
    details: Details | null;
    canEdit: boolean;
}

const CONGRESSUS = '/integrations/congressus';

// The Congressus page of Koppelingen: the vereniging's API key and the sale invoices it reads
// (docs/ARCHITECTURE.md 4.4). Only the penningmeester of an approved vereniging changes it.
export default function Congressus({ integration, details, canEdit }: Props) {
    const k = useMessages().koppelingen;
    const format = useFormat();

    return (
        <IntegrationPage
            integration={integration}
            canEdit={canEdit}
            line={details ? k.congressusSaved(format.date(details.savedAt)) : undefined}
            actions={
                <>
                    <Button onClick={() => router.post(`${CONGRESSUS}/sync`, {}, { preserveScroll: true })}>
                        {k.syncNow}
                    </Button>
                    <Connect integration={integration} label={k.congressusReplace} variant="outline" />
                    <Disconnect action={CONGRESSUS} confirm={k.congressusRemoveConfirm} />
                </>
            }
        >
            {details && <SyncStatus details={details} />}
        </IntegrationPage>
    );
}

/** How the last sale invoice sync ended, and the invoices it refused. */
function SyncStatus({ details }: { details: Details }) {
    const k = useMessages().koppelingen;
    const format = useFormat();
    const { syncOutcome, syncedAt, syncAttemptedAt, refused, invoices } = details;

    return (
        <div className="flex flex-col gap-3">
            {syncOutcome === null && <p className="text-sm text-muted-foreground">{k.syncNever}</p>}
            {syncedAt && <p className="text-sm">{k.syncRead(invoices, format.dateTime(syncedAt))}</p>}
            {syncOutcome !== null && syncOutcome !== 'synced' && (
                <Alert variant="destructive">
                    <AlertDescription>
                        {k.syncOutcomes[syncOutcome]}
                        {syncAttemptedAt && ` ${k.syncAttempted(format.dateTime(syncAttemptedAt))}`}
                    </AlertDescription>
                </Alert>
            )}
            {refused.length > 0 && (
                <Alert variant="destructive">
                    <AlertDescription>
                        <p>{k.syncRefused(refused.length)}</p>
                        <ul className="list-disc pl-5">
                            {refused.map((one, index) => (
                                <li key={`${one.id ?? 'none'}-${one.field}-${index}`}>
                                    {k.syncRefusedInvoice(one.id, one.field)}
                                </li>
                            ))}
                        </ul>
                    </AlertDescription>
                </Alert>
            )}
        </div>
    );
}
