// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link } from '@inertiajs/react';
import { NotebookPenIcon, PlusIcon, Undo2Icon } from 'lucide-react';

import { useBoekjaar } from '@/components/boekjaar-menu';
import { DataTableColumnHeader } from '@/components/data-table/column-header';
import { DataTable, type DataTableColumn } from '@/components/data-table/data-table';
import { type FacetFilter, narrowed, type TableState } from '@/components/data-table/state';
import { Page } from '@/components/page';
import { Badge } from '@/components/ui/badge';
import { buttonVariants } from '@/components/ui/button';
import { Empty, EmptyContent, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle } from '@/components/ui/empty';
import { useFormat, useMessages } from '@/lang';

interface Entry {
    id: number;
    /** The number in its boekjaar, as "2026-0042". */
    number: string;
    date: string;
    description: string;
    /** The first kostenplaats of its lines, as "210 Borrel". */
    kostenplaats: string | null;
    /** The total of the debit lines, in cents. */
    cents: number;
    /** A reversal or a corrected entry. */
    correction: boolean;
}

interface Props {
    canBook: boolean;
    /** The shown boekjaar is the first one, which holds the beginbalans. */
    beginbalans: boolean;
    /** The label of every kostenplaats by its id, as "210 Borrel". */
    kostenplaatsen: Record<string, string>;
    rows: Entry[];
    table: TableState;
}

const BOEKINGEN = '/boekingen';
const KINDS = ['uit', 'in', 'overboeking', 'memoriaal'] as const;

/** The entries of a boekjaar, the newest first, as a data table (#1300). */
export default function Index({ canBook, beginbalans, kostenplaatsen, rows, table }: Props) {
    const t = useMessages();
    const b = t.boekingen;
    const { id: boekjaar, label: year } = useBoekjaar();
    const format = useFormat();
    const filters: FacetFilter[] = [
        {
            name: 'kostenplaats',
            title: t.common.kostenplaats,
            options: [
                ...Object.entries(kostenplaatsen)
                    .sort(([, one], [, other]) => one.localeCompare(other))
                    .map(([value, label]) => ({ value, label })),
                // The server's value for an entry without a kostenplaats.
                { value: '0', label: b.withoutKostenplaats },
            ],
        },
        {
            name: 'soort',
            title: b.kind,
            options: KINDS.map((kind) => ({ value: kind, label: t.newBooking.kinds[kind] })),
        },
        {
            name: 'correctie',
            title: b.correction,
            options: (['ja', 'nee'] as const).map((value) => ({ value, label: b.corrections[value] })),
        },
    ];
    const columns: DataTableColumn<Entry>[] = [
        {
            id: 'nummer',
            accessorKey: 'number',
            header: ({ column }) => <DataTableColumnHeader column={column} title={b.number} />,
            cell: ({ row }) => (
                <span className="flex flex-col tabular-nums">
                    {row.original.number}
                    <span className="font-normal text-muted-foreground sm:hidden">
                        {format.date(row.original.date)}
                    </span>
                </span>
            ),
            meta: { className: 'w-28' },
        },
        {
            id: 'datum',
            accessorKey: 'date',
            header: ({ column }) => <DataTableColumnHeader column={column} title={t.common.date} />,
            cell: ({ row }) => format.date(row.original.date),
            meta: { className: 'hidden w-32 tabular-nums sm:table-cell' },
        },
        {
            id: 'omschrijving',
            accessorKey: 'description',
            header: ({ column }) => <DataTableColumnHeader column={column} title={t.common.description} />,
            cell: ({ row }) => (
                <span className="inline-flex flex-wrap items-center gap-2">
                    {row.original.description}
                    {row.original.correction && (
                        <Badge variant="secondary">
                            <Undo2Icon />
                            {b.correction}
                        </Badge>
                    )}
                </span>
            ),
        },
        {
            id: 'kostenplaats',
            accessorKey: 'kostenplaats',
            header: ({ column }) => <DataTableColumnHeader column={column} title={t.common.kostenplaats} />,
            cell: ({ row }) => row.original.kostenplaats ?? '',
            meta: { className: 'hidden md:table-cell' },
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
    ];
    const newEntry = (
        <Link href={`${BOEKINGEN}/nieuw`} className={buttonVariants()}>
            <PlusIcon data-icon="inline-start" />
            {b.new}
        </Link>
    );
    const empty = table.page.total === 0 && !narrowed(table, filters);

    return (
        <Page
            title={t.navigation.boekingen}
            action={
                (beginbalans || canBook) && (
                    <div className="flex flex-wrap gap-2">
                        {beginbalans && (
                            <Link href="/beginbalans" className={buttonVariants({ variant: 'outline' })}>
                                {t.navigation.beginbalans}
                            </Link>
                        )}
                        {canBook && newEntry}
                    </div>
                )
            }
        >
            {empty ? (
                <Empty className="border border-dashed">
                    <EmptyHeader>
                        <EmptyMedia variant="icon">
                            <NotebookPenIcon />
                        </EmptyMedia>
                        <EmptyTitle>{b.emptyTitle}</EmptyTitle>
                        <EmptyDescription>{b.emptyLine}</EmptyDescription>
                    </EmptyHeader>
                    {canBook && <EmptyContent>{newEntry}</EmptyContent>}
                </Empty>
            ) : (
                <DataTable
                    href={`${BOEKINGEN}?boekjaar=${boekjaar}`}
                    state={table}
                    data={rows}
                    columns={columns}
                    defaultSort={{ sort: 'nummer', dir: 'desc' }}
                    filters={filters}
                    search={{ placeholder: b.search, label: b.searchIn(year) }}
                    caption={b.caption(year)}
                    count={b.count}
                    rowHref={(entry) => `${BOEKINGEN}/${entry.id}`}
                    rowLabel={(entry) => t.rekening.openEntry(entry.number)}
                />
            )}
        </Page>
    );
}
