// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link } from '@inertiajs/react';

import { type AdminPerson, AdminFrame } from '@/components/admin-frame';
import { Badge } from '@/components/ui/badge';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useMessages } from '@/lang';
import type { Messages } from '@/lang/nl';

/** The metadata of a vereniging the dashboard reads; never its books. */
export interface AdminVereniging {
    id: number;
    name: string;
    slug: string;
    status: keyof Messages['admin']['statuses'];
    users: number;
    journal_entries: number;
    documents: number;
    leaving: boolean;
    held: boolean;
    submitted_at: string | null;
    kvk_number: string | null;
    kvk_check: keyof Messages['admin']['kvkChecks'] | null;
    city: string | null;
    sign_in: keyof Messages['admin']['signIns'] | null;
    email_domain: string | null;
    board_role: keyof Messages['signup']['roles'] | null;
    about: string | null;
    link: string | null;
    fast_lane: boolean | null;
    kind: keyof Messages['signup']['kinds'] | null;
    btw_plichtig: boolean | null;
    kvk_extract: keyof Messages['admin']['kvkExtracts'] | null;
}

interface Props {
    base: string;
    admin: AdminPerson;
    pending: AdminVereniging[];
    others: AdminVereniging[];
}

/** The review queue of pending verenigingen, then every other vereniging, with metadata only. */
export default function Verenigingen({ base, admin, pending, others }: Props) {
    const a = useMessages().admin;

    return (
        <AdminFrame title={a.verenigingen} base={base} admin={admin}>
            <h1 className="text-2xl font-semibold tracking-tight">{a.verenigingen}</h1>
            <section aria-labelledby="queue" className="flex flex-col gap-3">
                <h2 id="queue" className="text-lg font-medium">
                    {a.queue}
                </h2>
                {pending.length === 0 ? (
                    <p className="text-muted-foreground">{a.queueEmpty}</p>
                ) : (
                    <Overview caption={a.caption} base={base} verenigingen={pending} />
                )}
            </section>
            {others.length > 0 && (
                <section aria-labelledby="others" className="flex flex-col gap-3">
                    <h2 id="others" className="text-lg font-medium">
                        {a.others}
                    </h2>
                    <Overview caption={a.verenigingenCaption} base={base} verenigingen={others} />
                </section>
            )}
        </AdminFrame>
    );
}

function Overview({ caption, base, verenigingen }: { caption: string; base: string; verenigingen: AdminVereniging[] }) {
    const t = useMessages();
    const a = t.admin;

    return (
        <div className="overflow-x-auto rounded-lg border">
            <Table>
                <TableCaption className="sr-only">{caption}</TableCaption>
                <TableHeader className="bg-muted">
                    <TableRow>
                        <TableHead scope="col">{t.common.name}</TableHead>
                        <TableHead scope="col">{a.status}</TableHead>
                        <TableHead scope="col" className="hidden text-right sm:table-cell">
                            {a.users}
                        </TableHead>
                        <TableHead scope="col" className="hidden text-right md:table-cell">
                            {a.entries}
                        </TableHead>
                        <TableHead scope="col" className="hidden text-right md:table-cell">
                            {a.documents}
                        </TableHead>
                    </TableRow>
                </TableHeader>
                <TableBody>
                    {verenigingen.map((vereniging) => (
                        <TableRow key={vereniging.id}>
                            <TableHead scope="row" className="font-normal whitespace-normal">
                                <Link
                                    href={`${base}/verenigingen/${vereniging.id}`}
                                    className="font-medium underline-offset-4 hover:underline"
                                >
                                    {vereniging.name}
                                </Link>
                                <div className="text-muted-foreground">/v/{vereniging.slug}</div>
                                {vereniging.kvk_check && (
                                    <div className="flex flex-wrap items-center gap-2 text-muted-foreground">
                                        {a.kvkChecks[vereniging.kvk_check]}
                                        {vereniging.fast_lane && <Badge>{a.fast}</Badge>}
                                    </div>
                                )}
                            </TableHead>
                            <TableCell>
                                <Badge variant={vereniging.status === 'suspended' ? 'destructive' : 'outline'}>
                                    {a.statuses[vereniging.status]}
                                </Badge>
                            </TableCell>
                            <TableCell className="hidden text-right tabular-nums sm:table-cell">
                                {vereniging.users}
                            </TableCell>
                            <TableCell className="hidden text-right tabular-nums md:table-cell">
                                {vereniging.journal_entries}
                            </TableCell>
                            <TableCell className="hidden text-right tabular-nums md:table-cell">
                                {vereniging.documents}
                            </TableCell>
                        </TableRow>
                    ))}
                </TableBody>
            </Table>
        </div>
    );
}
