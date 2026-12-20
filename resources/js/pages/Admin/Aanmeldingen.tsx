// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, router } from '@inertiajs/react';
import { InboxIcon, MessageCircleQuestionIcon, MessageSquareReplyIcon, ZapIcon } from 'lucide-react';

import type { AdminPerson } from '@/components/admin-sidebar';
import { Badge } from '@/components/ui/badge';
import { Empty, EmptyHeader, EmptyMedia, EmptyTitle } from '@/components/ui/empty';
import { Switch } from '@/components/ui/switch';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { AdminLayout } from '@/layouts/AdminLayout';
import { useFormat, useMessages } from '@/lang';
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
}

/** The switch of the signup, then the review queue: the fast lane first, then the oldest signup, with metadata only. */
export default function Aanmeldingen({ base, admin, pendingCount, logoCount, pending, signupsOpen, questions }: Props) {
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
        </AdminLayout>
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
