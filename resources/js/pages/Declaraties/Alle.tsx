// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { DataTableColumnHeader } from '@/components/data-table/column-header';
import { DataTable, type DataTableColumn } from '@/components/data-table/data-table';
import { type FacetFilter, narrowed, type TableState } from '@/components/data-table/state';
import { type DeclaratieStatus, StatusBadge } from '@/components/declaratie-status';
import { Page } from '@/components/page';
import { Empty, EmptyHeader, EmptyTitle } from '@/components/ui/empty';
import { useFormat, useMessages } from '@/lang';

interface Declaratie {
    id: number;
    href: string;
    date: string;
    person: string;
    description: string;
    cents: number;
    /** The IBAN in groups of four, or null once it was removed. */
    iban: string | null;
    status: DeclaratieStatus;
}

interface Props {
    /** Everyone who submitted a declaratie in the boekjaar, by name. */
    people: { id: number; name: string }[];
    rows: Declaratie[];
    table: TableState;
}

const ALLE = '/declaraties/alle';
const STATUSES: DeclaratieStatus[] = ['ingediend', 'goedgekeurd', 'afgewezen', 'uitbetaald'];

/** Every declaratie of a boekjaar as a data table, for whoever reads them all (#1300). */
export default function Alle({ people, rows, table }: Props) {
    const t = useMessages();
    const d = t.declaraties;
    const format = useFormat();
    const filters: FacetFilter[] = [
        {
            name: 'status',
            title: t.common.status,
            options: STATUSES.map((value) => ({ value, label: d.status[value] })),
        },
        {
            name: 'persoon',
            title: d.person,
            options: people.map((person) => ({ value: String(person.id), label: person.name })),
        },
    ];
    const columns: DataTableColumn<Declaratie>[] = [
        {
            id: 'omschrijving',
            accessorKey: 'description',
            header: ({ column }) => <DataTableColumnHeader column={column} title={t.common.description} />,
            cell: ({ row }) => (
                <span className="flex flex-col">
                    {row.original.description}
                    <span className="font-normal text-muted-foreground md:hidden">
                        <span className="tabular-nums sm:hidden">{format.date(row.original.date)} · </span>
                        {row.original.person}
                    </span>
                </span>
            ),
        },
        {
            id: 'datum',
            accessorKey: 'date',
            header: ({ column }) => <DataTableColumnHeader column={column} title={t.common.date} />,
            cell: ({ row }) => format.date(row.original.date),
            meta: { className: 'hidden w-32 tabular-nums sm:table-cell' },
        },
        {
            id: 'persoon',
            accessorKey: 'person',
            header: ({ column }) => <DataTableColumnHeader column={column} title={d.person} />,
            cell: ({ row }) => row.original.person,
            meta: { className: 'hidden md:table-cell' },
        },
        {
            id: 'iban',
            header: d.iban,
            enableSorting: false,
            cell: ({ row }) => row.original.iban ?? '–',
            meta: { className: 'hidden tabular-nums lg:table-cell' },
        },
        {
            id: 'bedrag',
            accessorKey: 'cents',
            header: ({ column }) => (
                <DataTableColumnHeader column={column} title={t.common.amount} className="justify-end" />
            ),
            cell: ({ row }) => format.money(row.original.cents),
            meta: { className: 'text-right tabular-nums' },
        },
        {
            id: 'status',
            accessorKey: 'status',
            header: ({ column }) => <DataTableColumnHeader column={column} title={t.common.status} />,
            cell: ({ row }) => <StatusBadge status={row.original.status} />,
        },
    ];
    const empty = table.page.total === 0 && !narrowed(table, filters);

    return (
        <Page title={t.navigation.alleDeclaraties} crumbs={[{ label: t.navigation.declaraties, href: '/declaraties' }]}>
            {empty ? (
                <Empty className="border">
                    <EmptyHeader>
                        <EmptyTitle>{d.emptyYear}</EmptyTitle>
                    </EmptyHeader>
                </Empty>
            ) : (
                <DataTable
                    href={ALLE}
                    state={table}
                    data={rows}
                    columns={columns}
                    defaultSort={{ sort: 'datum', dir: 'desc' }}
                    filters={filters}
                    search={{ placeholder: d.allSearch, label: d.allSearch }}
                    caption={d.allCaption}
                    count={d.allCount}
                    rowHref={(declaratie) => declaratie.href}
                    rowLabel={(declaratie) => d.open(declaratie.description)}
                />
            )}
        </Page>
    );
}
