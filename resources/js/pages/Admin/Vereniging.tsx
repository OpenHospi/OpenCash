// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, usePage } from '@inertiajs/react';
import { CheckIcon, CopyIcon } from 'lucide-react';
import { type ReactNode, useState } from 'react';

import { AdminNotice } from '@/components/admin-notice';
import { type AdminQuestion, ReviewDecisions, ReviewQuestions } from '@/components/admin-review';
import type { AdminPerson } from '@/components/admin-sidebar';
import { FormDialog } from '@/components/form-dialog';

import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Textarea } from '@/components/ui/textarea';
import { AdminLayout } from '@/layouts/AdminLayout';
import { useFormat, useMessages, validationMessage } from '@/lang';
import type { Messages } from '@/lang/nl';
import type { AdminVereniging } from './Verenigingen';
import { useForm } from '@/lib/form';

interface Props {
    base: string;
    admin: AdminPerson;
    pendingCount: number;
    logoCount: number;
    vereniging: AdminVereniging;
    takeover: Takeover | null;
    questions: AdminQuestion[];
    contact: Contact | null;
}

/** Who applied and how the vereniging is reached, for the review and to contact the applicant. */
interface Contact {
    name: string;
    email: string;
    role_address: string;
}

/** The last takeover request of the vereniging, as the admin view shows it: no name, no address. */
interface Takeover {
    board_role: keyof Messages['signup']['roles'];
    extract_signed_at: string;
    requested_at: string;
    objections_end: string;
    objected_at: string | null;
    approved_at: string | null;
    refused_at: string | null;
    invited_at: string | null;
}

/** The metadata of one vereniging, with the decisions of the stichting's bestuur for that role. */
export default function Vereniging({
    base,
    admin,
    pendingCount,
    logoCount,
    vereniging,
    takeover,
    questions,
    contact,
}: Props) {
    const t = useMessages();
    const a = t.admin;
    const { date } = useFormat();
    const page = usePage();
    const changed = page.flash.changed === true;
    const sent = page.flash.noticeSent === true;
    const href = `${base}/verenigingen/${vereniging.id}`;
    const facts: [string, string | number][] = [
        [a.status, a.statuses[vereniging.status]],
        [a.users, vereniging.users],
        [a.entries, vereniging.journal_entries],
        [a.documents, vereniging.documents],
    ];
    const signup = (
        [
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
        ] satisfies [string, string | null][]
    ).filter((fact): fact is [string, string] => fact[1] !== null);
    const pending = vereniging.status === 'pending';
    const objection = vereniging.objection_received_on;
    const notes = [vereniging.held && a.held, objection && a.objectionRuns(date(objection))].filter(
        (note) => typeof note === 'string',
    );

    return (
        <AdminLayout
            title={vereniging.name}
            base={base}
            admin={admin}
            pendingCount={pendingCount}
            logoCount={logoCount}
            section={pending ? 'aanmeldingen' : 'verenigingen'}
            crumb={
                pending ? { label: a.queue, href: `${base}/aanmeldingen` } : { label: a.verenigingen, href: `${base}/` }
            }
        >
            {changed && (
                <Alert role="status">
                    <CheckIcon />
                    <AlertDescription>{a.changed}</AlertDescription>
                </Alert>
            )}
            {sent && (
                <Alert role="status">
                    <CheckIcon />
                    <AlertDescription>{a.noticeSent}</AlertDescription>
                </Alert>
            )}
            {vereniging.duplicate_of !== null && vereniging.duplicate_on && vereniging.duplicate_name && (
                <Alert variant="attention">
                    <CopyIcon />
                    <AlertTitle>{a.duplicate}</AlertTitle>
                    <AlertDescription>
                        <Link
                            href={`${base}/verenigingen/${vereniging.duplicate_of}`}
                            className="underline underline-offset-4"
                        >
                            {a.duplicateOn[vereniging.duplicate_on](vereniging.duplicate_name)}
                        </Link>
                    </AlertDescription>
                </Alert>
            )}
            <div className="grid items-start gap-4 lg:grid-cols-2">
                <Facts title={a.details} facts={facts} />
                {signup.length > 0 && <Facts title={a.signup} facts={signup} />}
                {contact && (
                    <Facts
                        title={a.applicant}
                        facts={[
                            [a.applicantName, contact.name],
                            [a.applicantEmail, <Mail key="email" address={contact.email} />],
                            [a.roleAddress, <Mail key="role" address={contact.role_address} />],
                        ]}
                    />
                )}
                {takeover && (
                    <TakeoverCard
                        takeover={takeover}
                        name={vereniging.name}
                        href={`${href}/takeover`}
                        decides={admin.role === 'bestuur'}
                    />
                )}
                {questions.length > 0 && <ReviewQuestions questions={questions} />}
                {(pending || admin.role === 'bestuur' || notes.length > 0) && (
                    <Card>
                        <CardHeader>
                            <CardTitle>
                                <h2>{a.decisions}</h2>
                            </CardTitle>
                        </CardHeader>
                        <CardContent className="flex flex-col gap-4">
                            {notes.map((note) => (
                                <p key={note}>{note}</p>
                            ))}
                            {pending && <ReviewDecisions name={vereniging.name} href={href} />}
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
                                    {vereniging.status === 'rejected' &&
                                        (objection ? (
                                            <>
                                                <Decide
                                                    label={a.objectionUphold}
                                                    title={a.objectionUpholdTitle(vereniging.name)}
                                                    line={a.objectionUpholdLine}
                                                    href={`${href}/objection/decision`}
                                                    method="post"
                                                    data={{ outcome: 'upheld' }}
                                                />
                                                <Decide
                                                    label={a.objectionDismiss}
                                                    title={a.objectionDismissTitle(vereniging.name)}
                                                    line={a.objectionDismissLine}
                                                    href={`${href}/objection/decision`}
                                                    method="post"
                                                    variant="outline"
                                                    data={{ outcome: 'dismissed' }}
                                                />
                                            </>
                                        ) : (
                                            <Objection name={vereniging.name} href={`${href}/objection`} />
                                        ))}
                                    <Hold name={vereniging.name} href={`${href}/hold`} held={vereniging.held} />
                                    <AdminNotice base={base} vereniging={vereniging} />
                                </div>
                            )}
                        </CardContent>
                    </Card>
                )}
            </div>
        </AdminLayout>
    );
}

/** An e-mail address the team writes to from its own mail. */
function Mail({ address }: { address: string }) {
    return (
        <a href={`mailto:${address}`} className="underline underline-offset-4">
            {address}
        </a>
    );
}

/** A card of label and value pairs, with actions under them. */
function Facts({ title, facts, children }: { title: string; facts: [string, ReactNode][]; children?: ReactNode }) {
    return (
        <Card>
            <CardHeader>
                <CardTitle>
                    <h2>{title}</h2>
                </CardTitle>
            </CardHeader>
            <CardContent>
                <dl className="grid grid-cols-[auto_1fr] gap-x-6 gap-y-2">
                    {facts.map(([label, value]) => (
                        <div key={label} className="contents">
                            <dt className="text-muted-foreground">{label}</dt>
                            <dd className="tabular-nums break-words">{value}</dd>
                        </div>
                    ))}
                </dl>
                {children}
            </CardContent>
        </Card>
    );
}

/**
 * The last takeover request: when, the claimed role, the extract's seal and where it stands; the
 * bestuur approves it after the days to object, or refuses it.
 */
function TakeoverCard({
    takeover,
    name,
    href,
    decides,
}: {
    takeover: Takeover;
    name: string;
    href: string;
    decides: boolean;
}) {
    const t = useMessages();
    const a = t.admin;
    const { dateTime } = useFormat();
    const state = takeover.invited_at
        ? 'invited'
        : takeover.approved_at
          ? 'approved'
          : takeover.refused_at
            ? 'refused'
            : takeover.objected_at
              ? 'objected'
              : 'open';
    const facts: [string, string][] = [
        [a.takeoverFacts.requested, dateTime(takeover.requested_at)],
        [a.takeoverFacts.role, t.signup.roles[takeover.board_role]],
        [a.takeoverFacts.sealed, dateTime(takeover.extract_signed_at)],
        [a.takeoverFacts.objectionsEnd, dateTime(takeover.objections_end)],
        [a.takeoverFacts.state, a.takeoverStates[state]],
    ];

    return (
        <Facts title={a.takeover} facts={facts}>
            {decides && state === 'open' && (
                <div className="mt-4 flex flex-wrap gap-2">
                    {new Date(takeover.objections_end).getTime() <= Date.now() && (
                        <Decide
                            label={a.takeoverApprove}
                            title={a.takeoverApproveTitle(name)}
                            line={a.takeoverApproveLine}
                            href={href}
                            method="post"
                        />
                    )}
                    <Decide label={a.takeoverRefuse} title={a.takeoverRefuseTitle(name)} href={href} method="delete" />
                </div>
            )}
        </Facts>
    );
}

/** Confirms one decision on a takeover request or a bezwaar. */
function Decide({
    label,
    title,
    line,
    href,
    method,
    variant = method === 'post' ? 'default' : 'outline',
    data = {},
}: {
    label: string;
    title: string;
    line?: string;
    href: string;
    method: 'post' | 'delete';
    variant?: 'default' | 'outline';
    data?: Record<string, string>;
}) {
    const [open, setOpen] = useState(false);
    const form = useForm(data);

    return (
        <FormDialog
            open={open}
            onOpenChange={setOpen}
            trigger={<Button variant={variant}>{label}</Button>}
            title={title}
            line={line}
            submit={label}
            disabled={form.processing}
            onSubmit={() => form.submit(method, href, { onFinish: () => setOpen(false) })}
        />
    );
}

/** Records the day a bezwaar against the rejection came in, which stops the deletion (ARCHITECTURE 4.3). */
function Objection({ name, href }: { name: string; href: string }) {
    const t = useMessages();
    const a = t.admin;
    const [open, setOpen] = useState(false);
    const form = useForm({ received_on: '' });
    const error = form.errors.received_on && validationMessage(t, form.errors.received_on);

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
            trigger={<Button variant="outline">{a.objection}</Button>}
            title={a.objectionTitle(name)}
            line={a.objectionLine}
            submit={a.objection}
            disabled={form.processing}
            onSubmit={() => form.post(href, { onSuccess: () => setOpen(false) })}
        >
            <Field data-invalid={error ? true : undefined}>
                <FieldLabel htmlFor="objection-received-on">{a.objectionReceived}</FieldLabel>
                <Input
                    id="objection-received-on"
                    type="date"
                    value={form.data.received_on}
                    onChange={(event) => form.setData('received_on', event.target.value)}
                    required
                    aria-invalid={error ? true : undefined}
                />
                <FieldError>{error}</FieldError>
            </Field>
        </FormDialog>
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
