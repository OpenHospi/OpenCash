// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { useForm, usePage } from '@inertiajs/react';
import { CheckIcon } from 'lucide-react';
import { useState } from 'react';

import { type AdminPerson, AdminFrame } from '@/components/admin-frame';
import { FormDialog } from '@/components/form-dialog';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Textarea } from '@/components/ui/textarea';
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
    const page = usePage();
    const changed = page.flash.changed === true;
    const href = `${base}/verenigingen/${vereniging.id}`;
    const facts: [string, string | number][] = [
        [a.slug, `/v/${vereniging.slug}`],
        [a.status, a.statuses[vereniging.status]],
        [a.users, vereniging.users],
        [a.entries, vereniging.journal_entries],
        [a.documents, vereniging.documents],
    ];
    const signup: [string, string | null][] = [
        [a.submitted, vereniging.submitted_at && date(vereniging.submitted_at)],
        [a.kvkNumber, vereniging.kvk_number],
        [a.kvkResult, vereniging.kvk_check && a.kvkChecks[vereniging.kvk_check]],
        [a.kvkExtract, vereniging.kvk_extract && a.kvkExtracts[vereniging.kvk_extract]],
        [a.fast, vereniging.fast_lane === null ? null : vereniging.fast_lane ? a.yes : a.no],
        [a.city, vereniging.city],
        [a.login, vereniging.sign_in && a.signIns[vereniging.sign_in]],
        [a.domain, vereniging.email_domain],
        [a.boardRole, vereniging.board_role && t.signup.roles[vereniging.board_role]],
        [a.kind, vereniging.kind && t.signup.kinds[vereniging.kind]],
        [t.signup.btw, vereniging.btw_plichtig === null ? null : vereniging.btw_plichtig ? a.yes : a.no],
        [a.about, vereniging.about],
        [a.link, vereniging.link],
    ];
    for (const [label, value] of signup) {
        if (value !== null) facts.push([label, value]);
    }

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
                        <dd className="tabular-nums break-words">{value}</dd>
                    </div>
                ))}
            </dl>
            {deletionStartedAt && <p>{a.deletionStarted(date(deletionStartedAt))}</p>}
            {vereniging.held && <p>{a.held}</p>}
            {admin.role === 'bestuur' && (
                <div className="flex flex-wrap gap-2">
                    {vereniging.status === 'suspended' ? (
                        <Reason
                            label={a.lift}
                            title={a.liftTitle(vereniging.name)}
                            href={`${href}/suspension`}
                            method="delete"
                        />
                    ) : (
                        vereniging.status !== 'rejected' && (
                            <Reason
                                label={a.suspend}
                                title={a.suspendTitle(vereniging.name)}
                                href={`${href}/suspension`}
                                method="post"
                            />
                        )
                    )}
                    <Hold name={vereniging.name} href={`${href}/hold`} held={vereniging.held} />
                    {vereniging.leaving && !vereniging.held && !deletionStartedAt && (
                        <StartDeletion name={vereniging.name} href={`${href}/deletion`} />
                    )}
                </div>
            )}
        </AdminFrame>
    );
}

/** Records or lifts a preservation order, which stops the retention schedule (ARCHITECTURE 4.11, 4.14). */
function Hold({ name, href, held }: { name: string; href: string; held: boolean }) {
    const a = useMessages().admin;
    const [open, setOpen] = useState(false);
    const form = useForm({});

    return (
        <FormDialog
            open={open}
            onOpenChange={setOpen}
            trigger={<Button variant="outline">{held ? a.holdLift : a.hold}</Button>}
            title={held ? a.holdLiftTitle(name) : a.holdTitle(name)}
            line={a.holdLine}
            submit={held ? a.holdLift : a.hold}
            disabled={form.processing}
            onSubmit={() => form.submit(held ? 'delete' : 'post', href, { onSuccess: () => setOpen(false) })}
        />
    );
}

/** Starts the deletion once the person ticks that no preservation order runs (ARCHITECTURE 4.11, 4.14). */
function StartDeletion({ name, href }: { name: string; href: string }) {
    const t = useMessages();
    const a = t.admin;
    const [open, setOpen] = useState(false);
    const form = useForm({ no_preservation_order: false });
    const error = form.errors.no_preservation_order && validationMessage(t, form.errors.no_preservation_order);

    return (
        <FormDialog
            open={open}
            onOpenChange={(opening) => {
                if (opening) {
                    form.reset();
                    form.clearErrors();
                }
                setOpen(opening);
            }}
            trigger={<Button variant="destructive">{a.deletion}</Button>}
            title={a.deletionTitle(name)}
            submit={a.deletion}
            disabled={!form.data.no_preservation_order || form.processing}
            onSubmit={() => form.post(href, { onSuccess: () => setOpen(false) })}
        >
            <Field orientation="horizontal" data-invalid={error ? true : undefined}>
                <Checkbox
                    id="no-preservation-order"
                    checked={form.data.no_preservation_order}
                    onCheckedChange={(value) => form.setData('no_preservation_order', value === true)}
                    aria-invalid={error ? true : undefined}
                    aria-describedby={error ? 'no-preservation-order-error' : undefined}
                />
                <FieldLabel htmlFor="no-preservation-order" className="font-normal">
                    {a.noPreservationOrder}
                </FieldLabel>
            </Field>
            <FieldError id="no-preservation-order-error">{error}</FieldError>
        </FormDialog>
    );
}

/**
 * Suspends a vereniging or lifts its suspension, with the reason the admin log keeps beside its
 * chain; the server sets the status.
 */
function Reason({
    label,
    title,
    href,
    method,
}: {
    label: string;
    title: string;
    href: string;
    method: 'post' | 'delete';
}) {
    const t = useMessages();
    const a = t.admin;
    const [open, setOpen] = useState(false);
    const form = useForm({ reason: '' });
    const error = form.errors.reason && validationMessage(t, form.errors.reason);
    const id = `${method}-reason`;

    return (
        <FormDialog
            open={open}
            onOpenChange={(opening) => {
                if (opening) {
                    form.reset();
                    form.clearErrors();
                }
                setOpen(opening);
            }}
            trigger={<Button variant={method === 'post' ? 'destructive' : 'outline'}>{label}</Button>}
            title={title}
            line={a.reasonPrivacy}
            submit={label}
            disabled={form.processing}
            onSubmit={() => form.submit(method, href, { onSuccess: () => setOpen(false) })}
        >
            <Field data-invalid={error ? true : undefined}>
                <FieldLabel htmlFor={id}>{a.reason}</FieldLabel>
                <Textarea
                    id={id}
                    value={form.data.reason}
                    onChange={(event) => form.setData('reason', event.target.value)}
                    maxLength={500}
                    required
                    aria-invalid={error ? true : undefined}
                />
                <FieldError>{error}</FieldError>
            </Field>
        </FormDialog>
    );
}
