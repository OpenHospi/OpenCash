// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router } from '@inertiajs/react';
import { useId, useState } from 'react';

import { Hint } from '@/components/hint';
import { Connect, Disconnect, type Integration, IntegrationPage } from '@/components/integration';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Field, FieldError, FieldLabel, FieldLegend, FieldSet } from '@/components/ui/field';
import { Switch } from '@/components/ui/switch';
import { useFormat, useMessages, validationMessage } from '@/lang';

type SyncOutcome = 'synced' | 'expired' | 'refused' | 'no_financial_module' | 'unreachable' | 'too_long';

interface Status {
    id: number;
    name: string;
    archived: boolean;
    deceased: boolean;
}

/** Which members the member sync reads, whether they sign in, and how its last run ended. */
interface Members {
    statuses: Status[] | null;
    statusesError: string | null;
    /** Null for every status that is neither archived nor deceased. */
    chosen: number[] | null;
    signIn: boolean;
    /** Whether the vereniging signs in through its Congressus website. */
    issuer: boolean;
    outcome: SyncOutcome | null;
    syncedAt: string | null;
    relaties: number;
    users: number;
}

/** When the key was saved and how the last invoice sync ended; the key never reaches the page. */
interface Details {
    savedAt: string;
    syncOutcome: SyncOutcome | null;
    syncedAt: string | null;
    syncAttemptedAt: string | null;
    refused: { id: number | null; field: string }[];
    invoices: number;
    members: Members;
}

interface Props {
    integration: Integration;
    details: Details | null;
    canEdit: boolean;
    errors: Record<string, string>;
}

const CONGRESSUS = '/integrations/congressus';

// The Congressus page of Koppelingen: the vereniging's API key and the sale invoices it reads
// (docs/ARCHITECTURE.md 4.4). Only the penningmeester of an approved vereniging changes it.
export default function Congressus({ integration, details, canEdit, errors }: Props) {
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
            {details && <MemberSync members={details.members} canEdit={canEdit} error={errors.statuses} />}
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

// The member list is the access list (#995): the chosen statuses become relaties, and while the
// switch is on, members who sign in through the Congressus website without a role.
function MemberSync({ members, canEdit, error }: { members: Members; canEdit: boolean; error?: string }) {
    const t = useMessages();
    const k = t.koppelingen;
    const m = k.members;
    const format = useFormat();
    const id = useId();
    const defaults = (members.statuses ?? []).filter((status) => !status.archived && !status.deceased);
    const [chosen, setChosen] = useState<number[]>(members.chosen ?? defaults.map((status) => status.id));
    const save = (signIn: boolean, statuses: number[]) => {
        const standard =
            statuses.length === defaults.length && defaults.every((status) => statuses.includes(status.id));
        router.put(
            `${CONGRESSUS}/members`,
            { sign_in: signIn, ...(!standard && { statuses }) },
            { preserveScroll: true },
        );
    };

    return (
        <section aria-labelledby={`${id}-title`} className="flex flex-col gap-4">
            <h2 id={`${id}-title`} className="text-lg font-semibold">
                {m.title}
            </h2>
            <div className="flex items-center gap-3">
                <Switch
                    checked={members.signIn}
                    disabled={!canEdit}
                    aria-labelledby={`${id}-sign-in`}
                    onCheckedChange={(checked) => save(checked, chosen)}
                />
                <h3 id={`${id}-sign-in`} className="font-medium">
                    {m.signIn}
                </h3>
                <Hint text={m.signInHint} />
            </div>
            {members.signIn && !members.issuer && <p className="text-sm text-muted-foreground">{m.noIssuer}</p>}
            {members.statusesError && (
                <Alert variant="destructive">
                    <AlertDescription>{validationMessage(t, members.statusesError)}</AlertDescription>
                </Alert>
            )}
            {members.statuses && (
                <FieldSet data-invalid={error ? true : undefined}>
                    <FieldLegend variant="label">{m.statuses}</FieldLegend>
                    {members.statuses.map((status) => (
                        <Field key={status.id} orientation="horizontal">
                            <Checkbox
                                id={`${id}-status-${status.id}`}
                                checked={chosen.includes(status.id)}
                                disabled={!canEdit}
                                onCheckedChange={(checked) =>
                                    setChosen((now) =>
                                        checked === true ? [...now, status.id] : now.filter((one) => one !== status.id),
                                    )
                                }
                            />
                            <FieldLabel htmlFor={`${id}-status-${status.id}`} className="font-normal">
                                {status.name}
                                {status.archived && <span className="text-muted-foreground"> ({m.archived})</span>}
                                {status.deceased && <span className="text-muted-foreground"> ({m.deceased})</span>}
                            </FieldLabel>
                        </Field>
                    ))}
                    {error && <FieldError>{validationMessage(t, error)}</FieldError>}
                    {canEdit && (
                        <div>
                            <Button type="button" onClick={() => save(members.signIn, chosen)}>
                                {t.common.save}
                            </Button>
                        </div>
                    )}
                </FieldSet>
            )}
            {members.outcome === null && <p className="text-sm text-muted-foreground">{m.never}</p>}
            {members.syncedAt && (
                <p className="text-sm">{m.read(members.relaties, members.users, format.dateTime(members.syncedAt))}</p>
            )}
            {members.outcome !== null && members.outcome !== 'synced' && members.statusesError === null && (
                <Alert variant="destructive">
                    <AlertDescription>{k.syncOutcomes[members.outcome]}</AlertDescription>
                </Alert>
            )}
        </section>
    );
}
