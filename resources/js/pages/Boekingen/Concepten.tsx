// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, router } from '@inertiajs/react';
import { FilePenLineIcon, FolderOpenIcon, Trash2Icon } from 'lucide-react';

import { ClientDataTable } from '@/components/data-table/client-data-table';
import { DataTableColumnHeader } from '@/components/data-table/column-header';
import type { DataTableColumn } from '@/components/data-table/data-table';
import { Page } from '@/components/page';
import { RowActions, rowActionsCell } from '@/components/row-actions';
import { Badge } from '@/components/ui/badge';
import { Empty, EmptyHeader, EmptyMedia, EmptyTitle } from '@/components/ui/empty';
import { useFormat, useMessages } from '@/lang';
import type { Messages } from '@/lang/nl';

interface Concept {
    id: number;
    kind: keyof Messages['newBooking']['kinds'];
    /** The day it was last saved. */
    saved: string;
    /** What the form holds so far; any of it may still be empty. */
    date: string | null;
    description: string | null;
    /** The total of its lines, or null for a memoriaal. */
    cents: number | null;
}

/** Lists the signed-in person's own concepts; each opens its form again (docs/ARCHITECTURE.md 4.12). */
export default function Concepten({ concepts }: { concepts: Concept[] }) {
    const t = useMessages();
    const { date, money } = useFormat();
    const open = (concept: Concept) => `/boekingen/nieuw?concept=${concept.id}`;
    const name = (concept: Concept) => concept.description ?? t.newBooking.kinds[concept.kind];
    const columns: DataTableColumn<Concept>[] = [
        {
            id: 'omschrijving',
            accessorFn: name,
            header: ({ column }) => <DataTableColumnHeader column={column} title={t.common.description} />,
            cell: ({ row }) => (
                <>
                    <div className="flex flex-wrap items-center gap-2">
                        <Link href={open(row.original)} className="font-medium underline-offset-4 hover:underline">
                            {name(row.original)}
                        </Link>
                        <Badge variant="outline">{t.boekingen.concept}</Badge>
                    </div>
                    <div className="text-muted-foreground">{t.boekingen.conceptSaved(date(row.original.saved))}</div>
                </>
            ),
        },
        {
            id: 'soort',
            accessorFn: (concept) => t.newBooking.kinds[concept.kind],
            header: ({ column }) => <DataTableColumnHeader column={column} title={t.newBooking.kindLabel} />,
            meta: { className: 'hidden sm:table-cell' },
        },
        {
            id: 'datum',
            accessorKey: 'date',
            header: ({ column }) => <DataTableColumnHeader column={column} title={t.common.date} />,
            cell: ({ row }) => row.original.date && date(row.original.date),
            meta: { className: 'tabular-nums' },
        },
        {
            id: 'bedrag',
            accessorKey: 'cents',
            header: ({ column }) => (
                <DataTableColumnHeader column={column} title={t.common.amount} className="justify-end" />
            ),
            cell: ({ row }) => (row.original.cents === null ? '' : money(row.original.cents)),
            meta: { className: 'text-right tabular-nums' },
        },
        {
            id: 'acties',
            header: () => <span className="sr-only">{t.common.actions}</span>,
            enableSorting: false,
            meta: { className: rowActionsCell },
            cell: ({ row }) => (
                <RowActions
                    name={name(row.original)}
                    actions={[
                        { label: t.common.open, icon: FolderOpenIcon, href: open(row.original) },
                        {
                            label: t.common.remove,
                            icon: Trash2Icon,
                            destructive: true,
                            onSelect: () =>
                                router.delete(`/boekingen/concepten/${row.original.id}`, { preserveScroll: true }),
                        },
                    ]}
                />
            ),
        },
    ];

    return (
        <Page
            title={t.navigation.concepten}
            crumbs={[{ label: t.navigation.boekingen, href: '/boekingen' }]}
            line={t.boekingen.conceptsLine}
        >
            {concepts.length === 0 ? (
                <Empty className="border border-dashed">
                    <EmptyHeader>
                        <EmptyMedia variant="icon">
                            <FilePenLineIcon />
                        </EmptyMedia>
                        <EmptyTitle>{t.boekingen.noConcepts}</EmptyTitle>
                    </EmptyHeader>
                </Empty>
            ) : (
                <ClientDataTable data={concepts} columns={columns} caption={t.boekingen.conceptsCaption} />
            )}
        </Page>
    );
}
