// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router, usePage } from '@inertiajs/react';
import { CheckIcon } from 'lucide-react';
import { useState } from 'react';

import { type AdminPerson, AdminFrame } from '@/components/admin-frame';
import {
    AlertDialog,
    AlertDialogAction,
    AlertDialogCancel,
    AlertDialogContent,
    AlertDialogFooter,
    AlertDialogHeader,
    AlertDialogTitle,
} from '@/components/ui/alert-dialog';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { useFormat, useMessages, validationMessage } from '@/lang';
import type { AdminVereniging } from './Verenigingen';

interface Props {
    base: string;
    admin: AdminPerson;
    vereniging: AdminVereniging;
    deletionStartedAt: string | null;
}

/** The metadata of one vereniging, with the decisions of the stichting's bestuur for that role. */
export default function Vereniging({ base, admin, vereniging, deletionStartedAt }: Props) {
    const t = useMessages();
    const a = t.admin;
    const { date } = useFormat();
    const page = usePage<{ errors: Record<string, string> }>();
    const changed = page.flash.changed === true;
    const href = `${base}/verenigingen/${vereniging.id}`;
    const facts: [string, string | number][] = [
        [a.slug, `/v/${vereniging.slug}`],
        [a.status, a.statuses[vereniging.status]],
        [a.users, vereniging.users],
        [a.entries, vereniging.journal_entries],
        [a.documents, vereniging.documents],
    ];

    return (
        <AdminFrame title={vereniging.name} base={base} admin={admin}>
            <h1 className="text-2xl font-semibold tracking-tight">{vereniging.name}</h1>
            {changed && (
                <Alert role="status">
                    <CheckIcon />
                    <AlertDescription>{a.changed}</AlertDescription>
                </Alert>
            )}
            <dl className="grid max-w-xl grid-cols-[auto_1fr] gap-x-6 gap-y-2">
                {facts.map(([label, value]) => (
                    <div key={label} className="contents">
                        <dt className="text-muted-foreground">{label}</dt>
                        <dd className="tabular-nums">{value}</dd>
                    </div>
                ))}
            </dl>
            {deletionStartedAt && <p>{a.deletionStarted(date(deletionStartedAt))}</p>}
            {admin.role === 'bestuur' && (
                <div className="flex flex-wrap gap-2">
                    {vereniging.status !== 'suspended' && (
                        <Confirm
                            label={a.suspend}
                            title={a.suspendTitle(vereniging.name)}
                            onConfirm={() => router.post(`${href}/suspension`)}
                        />
                    )}
                    {!deletionStartedAt && (
                        <StartDeletion
                            name={vereniging.name}
                            href={`${href}/deletion`}
                            error={page.props.errors.no_preservation_order}
                        />
                    )}
                </div>
            )}
        </AdminFrame>
    );
}

function Confirm({ label, title, onConfirm }: { label: string; title: string; onConfirm: () => void }) {
    const t = useMessages();
    const [open, setOpen] = useState(false);

    return (
        <>
            <Button variant="outline" onClick={() => setOpen(true)}>
                {label}
            </Button>
            <AlertDialog open={open} onOpenChange={setOpen}>
                <AlertDialogContent>
                    <AlertDialogHeader>
                        <AlertDialogTitle>{title}</AlertDialogTitle>
                    </AlertDialogHeader>
                    <AlertDialogFooter>
                        <AlertDialogCancel>{t.common.cancel}</AlertDialogCancel>
                        <AlertDialogAction
                            variant="destructive"
                            onClick={() => {
                                setOpen(false);
                                onConfirm();
                            }}
                        >
                            {label}
                        </AlertDialogAction>
                    </AlertDialogFooter>
                </AlertDialogContent>
            </AlertDialog>
        </>
    );
}

/** Starts the deletion once the person ticks that no preservation order runs (ARCHITECTURE 4.11, 4.14). */
function StartDeletion({ name, href, error }: { name: string; href: string; error?: string }) {
    const t = useMessages();
    const a = t.admin;
    const [open, setOpen] = useState(false);
    const [checked, setChecked] = useState(false);

    return (
        <>
            <Button variant="destructive" onClick={() => setOpen(true)}>
                {a.deletion}
            </Button>
            <AlertDialog open={open} onOpenChange={setOpen}>
                <AlertDialogContent>
                    <AlertDialogHeader>
                        <AlertDialogTitle>{a.deletionTitle(name)}</AlertDialogTitle>
                    </AlertDialogHeader>
                    <Field orientation="horizontal" data-invalid={error ? true : undefined}>
                        <Checkbox
                            id="no-preservation-order"
                            checked={checked}
                            onCheckedChange={(value) => setChecked(value === true)}
                        />
                        <FieldLabel htmlFor="no-preservation-order" className="font-normal">
                            {a.noPreservationOrder}
                        </FieldLabel>
                    </Field>
                    {error && <FieldError>{validationMessage(t, error)}</FieldError>}
                    <AlertDialogFooter>
                        <AlertDialogCancel>{t.common.cancel}</AlertDialogCancel>
                        <AlertDialogAction
                            variant="destructive"
                            disabled={!checked}
                            onClick={() => {
                                setOpen(false);
                                router.post(href, { no_preservation_order: checked });
                            }}
                        >
                            {a.deletion}
                        </AlertDialogAction>
                    </AlertDialogFooter>
                </AlertDialogContent>
            </AlertDialog>
        </>
    );
}
