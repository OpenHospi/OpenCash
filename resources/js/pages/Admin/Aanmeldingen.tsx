// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, router } from '@inertiajs/react';
import { CopyIcon, InboxIcon, MessageCircleQuestionIcon, MessageSquareReplyIcon, ZapIcon } from 'lucide-react';
import { useState } from 'react';

import type { AdminPerson } from '@/components/admin-sidebar';
import { FormDialog } from '@/components/form-dialog';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Empty, EmptyHeader, EmptyMedia, EmptyTitle } from '@/components/ui/empty';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Switch } from '@/components/ui/switch';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { Textarea } from '@/components/ui/textarea';
import { AdminLayout } from '@/layouts/AdminLayout';
import { useFormat, useMessages, validationMessage } from '@/lang';
import type { Messages } from '@/lang/nl';
import { useForm } from '@/lib/form';
import type { AdminVereniging } from './Verenigingen';

interface Props {
    base: string;
    admin: AdminPerson;
    pendingCount: number;
    logoCount: number;
    pending: AdminVereniging[];
    signupsOpen: boolean;
    /** The state of the last question of each signup, by the vereniging's id. */
    questions: Partial<Record<string, 'open' | 'answered'>>;
    kvkRequests: KvkNumberRequest[];
}

/** A KvK number a vereniging asks for after its signup, with what free.bedrijfsdata.nl listed for it. */
interface KvkNumberRequest {
    id: number;
    vereniging_id: number;
    name: string;
    kvk_number: string;
    kvk_check: keyof Messages['admin']['kvkChecks'];
    registered_name: string | null;
    registered_city: string | null;
    requested_at: string;
    fast_lane: boolean;
    kvk_extract: keyof Messages['admin']['kvkExtracts'] | null;
    /** Another administration holds the number by now, so only a rejection is left. */
    in_use: boolean;
}

/**
 * The switch of the signup, then the review queue: the fast lane first, then the oldest signup, with
 * metadata only; then the KvK numbers verenigingen ask for after their signup.
 */
export default function Aanmeldingen({
    base,
    admin,
    pendingCount,
    logoCount,
    pending,
    signupsOpen,
    questions,
    kvkRequests,
}: Props) {
    const t = useMessages();
    const a = t.admin;
    const { dateTime } = useFormat();

    return (
        <AdminLayout
            title={a.queue}
            base={base}
            admin={admin}
            pendingCount={pendingCount}
            logoCount={logoCount}
            section="aanmeldingen"
        >
            <div className="flex items-center gap-3">
                <Switch
                    checked={signupsOpen}
                    onCheckedChange={(open) =>
                        router.put(`${base}/aanmeldingen/open`, { open }, { preserveScroll: true })
                    }
                    aria-labelledby="signups-open"
                />
                <span id="signups-open" className="font-medium">
                    {a.signupsOpen}
                </span>
            </div>
            {pending.length === 0 ? (
                <Empty className="border border-dashed">
                    <EmptyHeader>
                        <EmptyMedia variant="icon">
                            <InboxIcon />
                        </EmptyMedia>
                        <EmptyTitle>{a.queueEmpty}</EmptyTitle>
                    </EmptyHeader>
                </Empty>
            ) : (
                <div className="overflow-x-auto rounded-lg border">
                    <Table>
                        <TableCaption className="sr-only">{a.caption}</TableCaption>
                        <TableHeader className="bg-muted">
                            <TableRow>
                                <TableHead scope="col">{t.common.name}</TableHead>
                                <TableHead scope="col">{a.kvkResult}</TableHead>
                                <TableHead scope="col" className="hidden md:table-cell">
                                    {a.login}
                                </TableHead>
                                <TableHead scope="col" className="hidden sm:table-cell">
                                    {a.submitted}
                                </TableHead>
                            </TableRow>
                        </TableHeader>
                        <TableBody>
                            {pending.map((vereniging) => (
                                <TableRow key={vereniging.id} className="align-top">
                                    <TableHead scope="row" className="font-normal whitespace-normal">
                                        <div className="flex flex-wrap items-center gap-2">
                                            <Link
                                                href={`${base}/verenigingen/${vereniging.id}`}
                                                className="font-medium underline-offset-4 hover:underline"
                                            >
                                                {vereniging.name}
                                            </Link>
                                            {vereniging.fast_lane && (
                                                <Badge variant="secondary">
                                                    <ZapIcon />
                                                    {a.fast}
                                                </Badge>
                                            )}
                                            <QuestionBadge state={questions[vereniging.id]} />
                                            {vereniging.duplicate_on && (
                                                <Badge variant="outline">
                                                    <CopyIcon />
                                                    {a.duplicate}
                                                </Badge>
                                            )}
                                        </div>
                                        {vereniging.city && (
                                            <div className="text-muted-foreground">{vereniging.city}</div>
                                        )}
                                    </TableHead>
                                    <TableCell className="whitespace-normal">
                                        {vereniging.kvk_check && a.kvkChecks[vereniging.kvk_check]}
                                    </TableCell>
                                    <TableCell className="hidden whitespace-normal md:table-cell">
                                        {vereniging.sign_in && a.signIns[vereniging.sign_in]}
                                    </TableCell>
                                    <TableCell className="hidden tabular-nums sm:table-cell">
                                        {vereniging.submitted_at && dateTime(vereniging.submitted_at)}
                                    </TableCell>
                                </TableRow>
                            ))}
                        </TableBody>
                    </Table>
                </div>
            )}
            {kvkRequests.length > 0 && <KvkRequests base={base} requests={kvkRequests} />}
        </AdminLayout>
    );
}

/** The KvK numbers verenigingen ask for after their signup, each to approve or to reject with a reason. */
function KvkRequests({ base, requests }: { base: string; requests: KvkNumberRequest[] }) {
    const t = useMessages();
    const a = t.admin;
    const { dateTime } = useFormat();

    return (
        <section aria-labelledby="kvk-requests" className="flex flex-col gap-3">
            <h2 id="kvk-requests" className="text-lg font-semibold">
                {a.kvkRequests}
            </h2>
            <div className="overflow-x-auto rounded-lg border">
                <Table>
                    <TableCaption className="sr-only">{a.kvkRequestsCaption}</TableCaption>
                    <TableHeader className="bg-muted">
                        <TableRow>
                            <TableHead scope="col">{t.common.name}</TableHead>
                            <TableHead scope="col">{a.kvkRegistered}</TableHead>
                            <TableHead scope="col" className="hidden sm:table-cell">
                                {a.kvkRequested}
                            </TableHead>
                            <TableHead scope="col">
                                <span className="sr-only">{a.decisions}</span>
                            </TableHead>
                        </TableRow>
                    </TableHeader>
                    <TableBody>
                        {requests.map((request) => (
                            <TableRow key={request.id} className="align-top">
                                <TableHead scope="row" className="font-normal whitespace-normal">
                                    <div className="flex flex-wrap items-center gap-2">
                                        <Link
                                            href={`${base}/verenigingen/${request.vereniging_id}`}
                                            className="font-medium underline-offset-4 hover:underline"
                                        >
                                            {request.name}
                                        </Link>
                                        {request.fast_lane && (
                                            <Badge variant="secondary">
                                                <ZapIcon />
                                                {a.fast}
                                            </Badge>
                                        )}
                                    </div>
                                    <div className="text-muted-foreground tabular-nums">{request.kvk_number}</div>
                                </TableHead>
                                <TableCell className="whitespace-normal">
                                    {[request.registered_name, request.registered_city].filter(Boolean).join(', ')}
                                    <div className="text-muted-foreground">{a.kvkChecks[request.kvk_check]}</div>
                                    {request.kvk_extract && (
                                        <div className="text-muted-foreground">
                                            {a.kvkExtract}: {a.kvkExtracts[request.kvk_extract]}
                                        </div>
                                    )}
                                </TableCell>
                                <TableCell className="hidden tabular-nums sm:table-cell">
                                    {dateTime(request.requested_at)}
                                </TableCell>
                                <TableCell>
                                    <div className="flex flex-wrap justify-end gap-2">
                                        {request.in_use ? (
                                            <Badge variant="outline">{a.kvkInUse}</Badge>
                                        ) : (
                                            <Approve base={base} request={request} />
                                        )}
                                        <Reject base={base} request={request} />
                                    </div>
                                </TableCell>
                            </TableRow>
                        ))}
                    </TableBody>
                </Table>
            </div>
        </section>
    );
}

/** Approves a requested KvK number, which applies at once. */
function Approve({ base, request }: { base: string; request: KvkNumberRequest }) {
    const a = useMessages().admin;
    const [open, setOpen] = useState(false);
    const form = useForm({});

    return (
        <FormDialog
            open={open}
            onOpenChange={setOpen}
            trigger={<Button size="sm">{a.kvkApprove}</Button>}
            title={a.kvkApproveTitle(request.kvk_number, request.name)}
            line={a.kvkApproveLine}
            submit={a.kvkApprove}
            disabled={form.processing}
            onSubmit={() =>
                form.post(`${base}/kvk-nummers/${request.id}/approval`, {
                    preserveScroll: true,
                    onSuccess: () => setOpen(false),
                })
            }
        />
    );
}

/** Rejects a requested KvK number with the reason the bestuur reads in the app and in one mail. */
function Reject({ base, request }: { base: string; request: KvkNumberRequest }) {
    const t = useMessages();
    const a = t.admin;
    const [open, setOpen] = useState(false);
    const form = useForm({ reason: '' });
    const error = form.errors.reason && validationMessage(t, form.errors.reason);
    const id = `kvk-reject-${request.id}`;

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
            trigger={
                <Button size="sm" variant="outline">
                    {a.kvkReject}
                </Button>
            }
            title={a.kvkRejectTitle(request.kvk_number, request.name)}
            line={a.reasonPrivacy}
            submit={a.kvkReject}
            disabled={form.processing}
            onSubmit={() =>
                form.post(`${base}/kvk-nummers/${request.id}/rejection`, {
                    preserveScroll: true,
                    onSuccess: () => setOpen(false),
                })
            }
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

/** Shows whether the team waits for the answer to its question, or has one to read. */
function QuestionBadge({ state }: { state: 'open' | 'answered' | undefined }) {
    const a = useMessages().admin;
    if (!state) {
        return null;
    }
    const Icon = state === 'open' ? MessageCircleQuestionIcon : MessageSquareReplyIcon;

    return (
        <Badge variant={state === 'answered' ? 'default' : 'outline'}>
            <Icon />
            {a.questionStates[state]}
        </Badge>
    );
}
