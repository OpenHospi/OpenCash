// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { usePage } from '@inertiajs/react';
import { Building2Icon, CheckIcon } from 'lucide-react';

import { AdminNotice } from '@/components/admin-notice';
import type { AdminPerson } from '@/components/admin-sidebar';
import { DataTableColumnHeader } from '@/components/data-table/column-header';
import { DataTable, type DataTableColumn } from '@/components/data-table/data-table';
import { type FacetFilter, narrowed, type TableState } from '@/components/data-table/state';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Empty, EmptyHeader, EmptyMedia, EmptyTitle } from '@/components/ui/empty';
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

/** What the list shows of a vereniging. */
type Listed = Pick<AdminVereniging, 'id' | 'name' | 'status' | 'users' | 'journal_entries' | 'documents'>;

interface Props {
    base: string;
    admin: AdminPerson;
    pendingCount: number;
    logoCount: number;
    rows: Listed[];
    table: TableState;
}

/** Every vereniging past its signup as a data table, with its metadata only (#1300). */
export default function Verenigingen({ base, admin, pendingCount, logoCount, rows, table }: Props) {
    const t = useMessages();
    const a = t.admin;
    const { url, flash } = usePage();
    const sent = flash.noticeSent === true;
    const filters: FacetFilter[] = [
        {
            name: 'status',
            title: a.status,
            options: (['active', 'suspended', 'rejected'] as const).map((value) => ({
                value,
                label: a.statuses[value],
            })),
        },
    ];
    const count = (title: string, id: string, key: 'users' | 'journal_entries' | 'documents', shown: string) =>
        ({
            id,
            accessorKey: key,
            header: ({ column }) => <DataTableColumnHeader column={column} title={title} className="justify-end" />,
            cell: ({ row }) => row.original[key],
            meta: { className: `hidden text-right tabular-nums ${shown}:table-cell` },
        }) satisfies DataTableColumn<Listed>;
    const columns: DataTableColumn<Listed>[] = [
        {
            id: 'naam',
            accessorKey: 'name',
            header: ({ column }) => <DataTableColumnHeader column={column} title={t.common.name} />,
            cell: ({ row }) => row.original.name,
        },
        {
            id: 'status',
            header: a.status,
            enableSorting: false,
            cell: ({ row }) => (
                <Badge variant={row.original.status === 'suspended' ? 'destructive' : 'outline'}>
                    {a.statuses[row.original.status]}
                </Badge>
            ),
        },
        count(a.users, 'gebruikers', 'users', 'sm'),
        count(a.entries, 'boekingen', 'journal_entries', 'md'),
        count(a.documents, 'documenten', 'documents', 'md'),
    ];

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
            {table.page.total === 0 && !narrowed(table, filters) ? (
                <Empty className="border border-dashed">
                    <EmptyHeader>
                        <EmptyMedia variant="icon">
                            <Building2Icon />
                        </EmptyMedia>
                        <EmptyTitle>{a.verenigingenEmpty}</EmptyTitle>
                    </EmptyHeader>
                </Empty>
            ) : (
                <DataTable
                    href={url.split('?')[0]}
                    state={table}
                    data={rows}
                    columns={columns}
                    defaultSort={{ sort: 'naam', dir: 'asc' }}
                    filters={filters}
                    search={{ placeholder: a.searchName, label: a.searchName }}
                    caption={a.verenigingenCaption}
                    count={a.verenigingenCount}
                    rowHref={(row) => `${base}/verenigingen/${row.id}`}
                />
            )}
        </AdminLayout>
    );
}
