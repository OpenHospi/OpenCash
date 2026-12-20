// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, usePage } from '@inertiajs/react';
import { Building2Icon, CheckIcon } from 'lucide-react';

import { AdminNotice } from '@/components/admin-notice';
import type { AdminPerson } from '@/components/admin-sidebar';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Empty, EmptyHeader, EmptyMedia, EmptyTitle } from '@/components/ui/empty';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { AdminLayout } from '@/layouts/AdminLayout';
import { useMessages } from '@/lang';
import type { Messages } from '@/lang/nl';

/** The metadata of a vereniging the dashboard reads; never its books. */
export interface AdminVereniging {
    id: number;
    name: string;
    status: keyof Messages['admin']['statuses'];
    users: number;
    journal_entries: number;
    documents: number;
    leaving: boolean;
    held: boolean;
    /** The day the bezwaar against its rejection came in, while it runs. */
    objection_received_on: string | null;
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
    /** The administration its signup may double, and what they share. */
    duplicate_of: number | null;
    duplicate_name: string | null;
    duplicate_on: keyof Messages['admin']['duplicateOn'] | null;
}

interface Props {
    base: string;
    admin: AdminPerson;
    pendingCount: number;
    logoCount: number;
    verenigingen: AdminVereniging[];
}

/** Every vereniging past its signup, with its metadata only. */
export default function Verenigingen({ base, admin, pendingCount, logoCount, verenigingen }: Props) {
    const t = useMessages();
    const a = t.admin;
    const sent = usePage().flash.noticeSent === true;

    return (
        <AdminLayout
            title={a.verenigingen}
            base={base}
            admin={admin}
            pendingCount={pendingCount}
            logoCount={logoCount}
            section="verenigingen"
            action={admin.role === 'bestuur' && <AdminNotice base={base} />}
        >
            {sent && (
                <Alert role="status">
                    <CheckIcon />
                    <AlertDescription>{a.noticeSent}</AlertDescription>
                </Alert>
            )}
            {verenigingen.length === 0 ? (
                <Empty className="border border-dashed">
                    <EmptyHeader>
                        <EmptyMedia variant="icon">
                            <Building2Icon />
                        </EmptyMedia>
                        <EmptyTitle>{a.verenigingenEmpty}</EmptyTitle>
                    </EmptyHeader>
                </Empty>
            ) : (
                <div className="overflow-x-auto rounded-lg border">
                    <Table>
                        <TableCaption className="sr-only">{a.verenigingenCaption}</TableCaption>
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
            )}
        </AdminLayout>
    );
}
