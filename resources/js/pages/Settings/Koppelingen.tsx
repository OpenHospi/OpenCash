// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router, usePage } from '@inertiajs/react';
import { CheckIcon } from 'lucide-react';
import { useState } from 'react';

import { SettingsLayout } from '@/components/settings-layout';
import { Alert, AlertDescription } from '@/components/ui/alert';
import {
    AlertDialog,
    AlertDialogAction,
    AlertDialogCancel,
    AlertDialogContent,
    AlertDialogDescription,
    AlertDialogFooter,
    AlertDialogHeader,
    AlertDialogTitle,
    AlertDialogTrigger,
} from '@/components/ui/alert-dialog';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { useVerenigingSections } from '@/lib/settings-sections';
import { useFormat, useMessages, validationMessage } from '@/lang';

interface Props {
    congressus: {
        savedAt: string;
        syncOutcome: SyncOutcome | null;
        syncedAt: string | null;
        syncAttemptedAt: string | null;
        refused: { id: number | null; field: string }[];
        invoices: number;
    } | null;
    mollie: { organization: string; connectedAt: string } | null;
    mollieAvailable: boolean;
    canEdit: boolean;
}

const SETTINGS = '/settings/koppelingen';
const MOLLIE = '/integrations/mollie';
const CONGRESSUS = '/integrations/congressus';

type SyncOutcome = 'synced' | 'expired' | 'refused' | 'no_financial_module' | 'unreachable';

// The settings section Koppelingen: the vereniging's Congressus API key (docs/ARCHITECTURE.md 4.4)
// and its own Mollie account, connected through Mollie Connect (5.1). No key or token reaches the
// page. Only the penningmeester of an approved vereniging connects or disconnects.
export default function Koppelingen({ congressus, mollie, mollieAvailable, canEdit }: Props) {
    const t = useMessages();
    const k = t.koppelingen;
    const format = useFormat();
    const sections = useVerenigingSections();
    const flash = usePage().flash;
    const outcome = flash.mollie;
    const message = typeof outcome === 'string' ? k.outcomes[outcome] : undefined;
    const queued = flash.congressus === 'queued';

    return (
        <SettingsLayout title={t.settings.vereniging.title} sections={sections} current={SETTINGS}>
            {message && (
                <Alert variant={outcome === 'connected' ? 'default' : 'destructive'}>
                    <AlertDescription>{message}</AlertDescription>
                </Alert>
            )}
            {queued && (
                <Alert>
                    <AlertDescription>{k.syncQueued}</AlertDescription>
                </Alert>
            )}
            <CongressusCard congressus={congressus} canEdit={canEdit} />
            <Card>
                <CardHeader>
                    <CardTitle className="flex items-center gap-2">
                        {k.names.mollie}
                        {mollie && (
                            <Badge variant="secondary">
                                <CheckIcon />
                                {k.connected}
                            </Badge>
                        )}
                    </CardTitle>
                    <CardDescription>
                        {mollie
                            ? k.connectedTo(mollie.organization, format.date(mollie.connectedAt))
                            : mollieAvailable
                              ? k.mollieLine
                              : k.unavailable}
                    </CardDescription>
                </CardHeader>
                {canEdit && mollieAvailable && (
                    <CardFooter>
                        {mollie ? (
                            <AlertDialog>
                                <AlertDialogTrigger render={<Button variant="outline" />}>
                                    {k.disconnect}
                                </AlertDialogTrigger>
                                <AlertDialogContent>
                                    <AlertDialogHeader>
                                        <AlertDialogTitle>{k.disconnect}</AlertDialogTitle>
                                        <AlertDialogDescription>{k.disconnectConfirm}</AlertDialogDescription>
                                    </AlertDialogHeader>
                                    <AlertDialogFooter>
                                        <AlertDialogCancel>{t.common.cancel}</AlertDialogCancel>
                                        <AlertDialogAction
                                            onClick={() => router.delete(MOLLIE, { preserveScroll: true })}
                                        >
                                            {k.disconnect}
                                        </AlertDialogAction>
                                    </AlertDialogFooter>
                                </AlertDialogContent>
                            </AlertDialog>
                        ) : (
                            <Button onClick={() => router.post(MOLLIE)}>{k.mollieConnect}</Button>
                        )}
                    </CardFooter>
                )}
            </Card>
        </SettingsLayout>
    );
}

/** The Congressus API key: saved once and never shown again, replaced or removed. */
function CongressusCard({ congressus, canEdit }: { congressus: Props['congressus']; canEdit: boolean }) {
    const t = useMessages();
    const k = t.koppelingen;
    const format = useFormat();
    const error = usePage().props.errors.key;
    const [key, setKey] = useState('');

    return (
        <Card>
            <CardHeader>
                <CardTitle className="flex items-center gap-2">
                    {k.names.congressus}
                    {congressus && (
                        <Badge variant="secondary">
                            <CheckIcon />
                            {k.connected}
                        </Badge>
                    )}
                </CardTitle>
                <CardDescription>
                    {congressus ? k.congressusSaved(format.date(congressus.savedAt)) : k.congressusLine}
                </CardDescription>
            </CardHeader>
            {congressus && <SyncStatus congressus={congressus} />}
            {canEdit && (
                <>
                    <CardContent>
                        <form
                            id="congressus-key"
                            onSubmit={(event) => {
                                event.preventDefault();
                                router.post(CONGRESSUS, { key }, { preserveScroll: true, onSuccess: () => setKey('') });
                            }}
                        >
                            <Field data-invalid={error ? true : undefined} className="max-w-md">
                                <FieldLabel htmlFor="congressus-api-key">{k.congressusKey}</FieldLabel>
                                <Input
                                    id="congressus-api-key"
                                    type="password"
                                    value={key}
                                    autoComplete="off"
                                    spellCheck={false}
                                    aria-invalid={error ? true : undefined}
                                    onChange={(event) => setKey(event.currentTarget.value)}
                                />
                                <FieldError>{error && validationMessage(t, error)}</FieldError>
                            </Field>
                        </form>
                    </CardContent>
                    <CardFooter className="gap-2">
                        <Button type="submit" form="congressus-key">
                            {congressus ? k.congressusReplace : k.congressusSave}
                        </Button>
                        {congressus && (
                            <Button
                                variant="outline"
                                onClick={() => router.post(`${CONGRESSUS}/sync`, {}, { preserveScroll: true })}
                            >
                                {k.syncNow}
                            </Button>
                        )}
                        {congressus && (
                            <AlertDialog>
                                <AlertDialogTrigger render={<Button variant="outline" />}>
                                    {k.congressusRemove}
                                </AlertDialogTrigger>
                                <AlertDialogContent>
                                    <AlertDialogHeader>
                                        <AlertDialogTitle>{k.congressusRemove}</AlertDialogTitle>
                                        <AlertDialogDescription>{k.congressusRemoveConfirm}</AlertDialogDescription>
                                    </AlertDialogHeader>
                                    <AlertDialogFooter>
                                        <AlertDialogCancel>{t.common.cancel}</AlertDialogCancel>
                                        <AlertDialogAction
                                            onClick={() => router.delete(CONGRESSUS, { preserveScroll: true })}
                                        >
                                            {k.congressusRemove}
                                        </AlertDialogAction>
                                    </AlertDialogFooter>
                                </AlertDialogContent>
                            </AlertDialog>
                        )}
                    </CardFooter>
                </>
            )}
        </Card>
    );
}

/** How the last sale invoice sync ended, and the invoices it refused. */
function SyncStatus({ congressus }: { congressus: NonNullable<Props['congressus']> }) {
    const k = useMessages().koppelingen;
    const format = useFormat();
    const { syncOutcome, syncedAt, syncAttemptedAt, refused, invoices } = congressus;
    const lastRead = syncedAt ? k.syncRead(invoices, format.dateTime(syncedAt)) : undefined;

    return (
        <CardContent className="flex flex-col gap-3">
            {syncOutcome === null && <p className="text-sm text-muted-foreground">{k.syncNever}</p>}
            {lastRead && <p className="text-sm">{lastRead}</p>}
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
        </CardContent>
    );
}
