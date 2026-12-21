// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, router } from '@inertiajs/react';

import { KindBadge, type AccountKind } from '@/components/account-link';
import { useBoekjaar } from '@/components/boekjaar-menu';
import { DataTableColumnHeader } from '@/components/data-table/column-header';
import { DataTable, type DataTableColumn } from '@/components/data-table/data-table';
import { type DateRange, DataTableDateFilter } from '@/components/data-table/popover-filter';
import { type FacetFilter, type TableState, tableHref } from '@/components/data-table/state';
import { ExportMenu } from '@/components/export-menu';
import type { Numbered } from '@/components/numbered-select';
import { Page } from '@/components/page';
import { Badge } from '@/components/ui/badge';
import { TableCell, TableHead, TableRow } from '@/components/ui/table';
import { useFormat, useMessages } from '@/lang';

interface Line {
    /** The entry's id, which its page opens on; null for a line of the XAF the vereniging switched with. */
    id: number | null;
    number: string;
    date: string;
    description: string;
    kostenplaats: string | null;
    debit: number;
    credit: number;
    /** The saldo after the line, over the lines the filters keep. */
    saldo: number;
    /** The entry reverses another, or another reverses it. */
    corrected: boolean;
}

/** The saldo at one edge of the page; `first` or `last` when it is the edge of the selection. */
interface Edge {
    date: string;
    saldo: number;
    first?: boolean;
    last?: boolean;
}

interface Props {
    account: { id: number; number: string; name: string; kind: AccountKind };
    /** The saldo before the page's first line. */
    begin: Edge;
    /** The saldo after the page's last line. */
    end: Edge;
    rows: Line[];
    table: TableState;
    range: DateRange;
    kostenplaatsen: Numbered[];
}

const SORT = { sort: 'datum', dir: 'asc' } as const;

/** Shows one account in the boekjaar as a data table, each line with the saldo the server computed (#1300). */
export default function Rekening({ account, begin, end, rows, table, range, kostenplaatsen }: Props) {
    const chosen = useBoekjaar();
    const t = useMessages();
    const r = t.rekening;
    const b = t.boekingen;
    const { date, money } = useFormat();
    const href = `/rapporten/grootboek/${account.id}`;
    const at = (next: DateRange) => {
        const params = new URLSearchParams({ boekjaar: String(chosen.id) });
        if (next.van) params.set('van', next.van);
        if (next.tot) params.set('tot', next.tot);
        return `${href}?${params}`;
    };
    const filters: FacetFilter[] = [
        {
            name: 'kostenplaats',
            title: t.common.kostenplaats,
            // The server's value for a line without a kostenplaats is 0.
            options: [
                ...kostenplaatsen.map(({ value, number, name }) => ({ value, label: `${number} ${name}` })),
                { value: '0', label: b.withoutKostenplaats },
            ],
        },
        {
            name: 'correctie',
            title: b.correction,
            options: (['ja', 'nee'] as const).map((value) => ({ value, label: b.corrections[value] })),
        },
    ];
    const current = tableHref(at(range), table, filters, SORT, {});
    const title = `${account.number} ${account.name}`;
    const entry = (line: Line) =>
        line.id === null ? (
            <span className="font-medium text-foreground">{line.number}</span>
        ) : (
            <Link
                href={`/boekingen/${line.id}`}
                className="font-medium text-foreground underline-offset-4 hover:underline"
                aria-label={r.openEntry(line.number)}
            >
                {line.number}
            </Link>
        );
    const columns: DataTableColumn<Line>[] = [
        {
            id: 'datum',
            accessorKey: 'date',
            header: ({ column }) => <DataTableColumnHeader column={column} title={t.common.date} />,
            cell: ({ row }) => date(row.original.date),
            meta: { className: 'hidden whitespace-nowrap tabular-nums sm:table-cell' },
        },
        {
            id: 'boeking',
            header: r.entry,
            enableSorting: false,
            cell: ({ row }) => entry(row.original),
            meta: { className: 'hidden tabular-nums sm:table-cell' },
        },
        {
            id: 'omschrijving',
            header: t.common.description,
            enableSorting: false,
            cell: ({ row }) => (
                <>
                    <div className="text-muted-foreground tabular-nums sm:hidden">
                        {entry(row.original)} · {date(row.original.date)}
                    </div>
                    {row.original.description}
                    {row.original.corrected && (
                        <Badge variant="outline" className="ml-2 font-normal">
                            {r.corrected}
                        </Badge>
                    )}
                </>
            ),
            meta: { className: 'hyphens-auto max-sm:wrap-anywhere sm:max-w-64' },
        },
        {
            id: 'kostenplaats',
            header: t.common.kostenplaats,
            enableSorting: false,
            cell: ({ row }) => row.original.kostenplaats ?? '',
            meta: { className: 'hidden lg:table-cell' },
        },
        {
            id: 'debet',
            header: t.rapporten.debit,
            enableSorting: false,
            cell: ({ row }) => (row.original.debit ? money(row.original.debit) : ''),
            meta: { className: 'text-right tabular-nums max-sm:px-1' },
        },
        {
            id: 'credit',
            header: t.rapporten.credit,
            enableSorting: false,
            cell: ({ row }) => (row.original.credit ? money(row.original.credit) : ''),
            meta: { className: 'text-right tabular-nums max-sm:px-1' },
        },
        {
            id: 'saldo',
            header: r.saldo,
            enableSorting: false,
            cell: ({ row }) => money(row.original.saldo),
            meta: { className: 'text-right tabular-nums max-sm:px-1' },
        },
    ];
    // Newest first, the page reads from the saldo after it down to the saldo before it.
    const [top, bottom] = table.query.dir === 'desc' ? [end, begin] : [begin, end];
    const edge = (at: Edge, muted: boolean) => (
        <TableRow className={muted ? 'bg-muted/50' : 'border-t-2 font-medium'}>
            <TableCell className="hidden tabular-nums sm:table-cell">{date(at.date)}</TableCell>
            <TableCell className="hidden sm:table-cell" />
            <TableHead scope="row">
                {at.first ? r.begin : at.last ? r.end : at === begin ? r.before : r.after}
            </TableHead>
            <TableCell className="hidden lg:table-cell" />
            <TableCell />
            <TableCell />
            <TableCell className="text-right font-medium tabular-nums max-sm:px-1">{money(at.saldo)}</TableCell>
        </TableRow>
    );

    return (
        <Page
            title={title}
            crumbs={[
                { label: t.navigation.rapporten },
                { label: t.navigation.grootboek, href: `/rapporten/grootboek?boekjaar=${chosen.id}` },
            ]}
            line={<KindBadge kind={account.kind} />}
            action={<ExportMenu href={current} />}
        >
            <DataTable
                href={at(range)}
                resetHref={at({ van: null, tot: null })}
                state={table}
                data={rows}
                columns={columns}
                defaultSort={SORT}
                filters={filters}
                search={{ placeholder: r.search, label: r.search }}
                caption={r.caption(title, chosen.label)}
                count={r.count}
                rowClassName={(line) => (line.corrected ? 'text-muted-foreground' : undefined)}
                before={edge(top, true)}
                after={edge(bottom, false)}
                controlsActive={range.van !== null || range.tot !== null}
                controls={
                    <DataTableDateFilter
                        title={t.common.date}
                        range={range}
                        onChange={(next) =>
                            router.get(tableHref(at(next), table, filters, SORT, {}), {}, { preserveScroll: true })
                        }
                    />
                }
            />
        </Page>
    );
}
