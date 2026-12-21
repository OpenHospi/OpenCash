// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link } from '@inertiajs/react';

import { DataTableColumnHeader } from '@/components/data-table/column-header';
import { DataTable, type DataTableColumn } from '@/components/data-table/data-table';
import { type FacetFilter, narrowed, type TableState } from '@/components/data-table/state';

import { BudgetWarningMark } from '@/components/budget-report';
import { ExportMenu } from '@/components/export-menu';
import { useBoekjaar } from '@/components/boekjaar-menu';
import { Page } from '@/components/page';
import { type Subkostenplaats, SubkostenplaatsenTable } from '@/components/subkostenplaatsen-table';
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from '@/components/ui/card';
import { useFormat, useMessages } from '@/lang';
import { cn } from 'cn';

interface Props {
    kostenplaats: { id: number; number: string; name: string; commissie: boolean; active: boolean };
    totals: { baten: number; lasten: number; saldo: number };
    /** The begrote saldo in the current version, the realised saldo less it and the warning on the lasten; null without a begroting. */
    budget: { saldo: number; left: number; warning: 'near' | 'over' | null } | null;
    /** Null when the kostenplaats has no subkostenplaatsen; the last row is "Zonder subkostenplaats". */
    split: Subkostenplaats[] | null;
    /** The subkostenplaatsen the lines filter on, by number. */
    subkostenplaatsen: { value: string; label: string }[];
    /** The accounts of the lines, by number. */
    accounts: { value: string; label: string }[];
    rows: Line[];
    table: TableState;
}

interface Line {
    /** Null for a line of the XAF the vereniging switched with. */
    id: number | null;
    number: string;
    date: string;
    description: string;
    account: string;
    subkostenplaats: string | null;
    /** Positive for baten, negative for lasten. */
    cents: number;
}

/** One kostenplaats in the boekjaar: its figures, the same per subkostenplaats, and its lines. */
export default function Kostenplaats({
    kostenplaats,
    totals,
    budget,
    split,
    subkostenplaatsen,
    accounts,
    rows,
    table,
}: Props) {
    const chosen = useBoekjaar();
    const t = useMessages();
    const a = t.subkostenplaatsen;
    const { date, money, signed } = useFormat();
    const year = chosen.label;
    const title = `${kostenplaats.number} ${kostenplaats.name}`;
    const href = `/rapporten/kostenplaatsen/${kostenplaats.id}`;
    const page = `${href}?boekjaar=${chosen.id}`;
    const filters: FacetFilter[] = [
        ...(split
            ? [
                  {
                      name: 'subkostenplaats',
                      title: a.label,
                      // The server's value for the lines without a subkostenplaats is 0.
                      options: [...subkostenplaatsen, { value: '0', label: a.without }],
                  },
              ]
            : []),
        { name: 'rekening', title: t.newBooking.account, options: accounts },
    ];
    const columns: DataTableColumn<Line>[] = [
        {
            id: 'datum',
            accessorKey: 'date',
            header: ({ column }) => <DataTableColumnHeader column={column} title={t.common.date} />,
            cell: ({ row }) => date(row.original.date),
            meta: { className: 'whitespace-nowrap tabular-nums' },
        },
        {
            id: 'omschrijving',
            accessorKey: 'description',
            header: ({ column }) => <DataTableColumnHeader column={column} title={t.common.description} />,
            cell: ({ row }) => (
                <>
                    {row.original.description}
                    <div className="text-muted-foreground tabular-nums">
                        {row.original.id === null ? (
                            row.original.number
                        ) : (
                            <Link
                                href={`/boekingen/${row.original.id}`}
                                className="underline-offset-4 hover:underline"
                                aria-label={t.rekening.openEntry(row.original.number)}
                            >
                                {row.original.number}
                            </Link>
                        )}
                    </div>
                </>
            ),
        },
        {
            id: 'rekening',
            accessorKey: 'account',
            header: ({ column }) => <DataTableColumnHeader column={column} title={t.newBooking.account} />,
            cell: ({ row }) => row.original.account,
            meta: { className: 'hidden md:table-cell' },
        },
        ...(split
            ? [
                  {
                      id: 'subkostenplaats',
                      header: a.label,
                      enableSorting: false,
                      cell: ({ row }: { row: { original: Line } }) => row.original.subkostenplaats ?? a.without,
                      meta: { className: 'hidden lg:table-cell' },
                  } satisfies DataTableColumn<Line>,
              ]
            : []),
        {
            id: 'bedrag',
            accessorKey: 'cents',
            header: ({ column }) => (
                <DataTableColumnHeader column={column} title={t.common.amount} className="justify-end" />
            ),
            cell: ({ row }) => money(row.original.cents),
            meta: { className: 'text-right tabular-nums' },
        },
    ];
    const figures = [
        { label: t.figures.baten, value: totals.baten },
        { label: t.figures.lasten, value: totals.lasten },
        { label: t.figures.saldo, value: totals.saldo },
    ];

    return (
        <Page
            title={title}
            crumbs={[
                { label: t.navigation.rapporten },
                {
                    label: t.navigation.kostenplaatsRapport,
                    href: `/rapporten/kostenplaatsen?boekjaar=${chosen.id}`,
                },
            ]}
            line={[
                kostenplaats.commissie && t.kostenplaatsen.commissie,
                !kostenplaats.active && t.kostenplaatsen.inactive,
            ]
                .filter(Boolean)
                .join(' · ')}
            action={<ExportMenu href={page} />}
        >
            <div className={cn('grid grid-cols-1 gap-4 sm:grid-cols-3', budget && 'sm:grid-cols-2 lg:grid-cols-4')}>
                {figures.map((figure) => (
                    <Card key={figure.label}>
                        <CardHeader>
                            <CardDescription>{figure.label}</CardDescription>
                            <CardTitle className="text-2xl font-semibold tabular-nums">{money(figure.value)}</CardTitle>
                        </CardHeader>
                    </Card>
                ))}
                {budget && (
                    <Card>
                        <CardHeader>
                            <CardDescription>{t.begroting.budget}</CardDescription>
                            <CardTitle className="text-2xl font-semibold tabular-nums">{money(budget.saldo)}</CardTitle>
                        </CardHeader>
                        <CardFooter className="gap-1 text-sm text-muted-foreground">
                            {budget.warning ? (
                                <BudgetWarningMark warning={budget.warning} text="visible" />
                            ) : (
                                t.begroting.left
                            )}
                            <span className="tabular-nums">{signed(budget.left)}</span>
                        </CardFooter>
                    </Card>
                )}
            </div>
            {split && (
                <Card>
                    <CardHeader>
                        <CardTitle>
                            <h2>{a.list}</h2>
                        </CardTitle>
                    </CardHeader>
                    <CardContent>
                        <SubkostenplaatsenTable kostenplaats={title} subkostenplaatsen={split} />
                    </CardContent>
                </Card>
            )}
            <section className="flex flex-col gap-3">
                <h2 className="text-lg font-semibold">{a.lines}</h2>
                {table.page.total === 0 && !narrowed(table, filters) ? (
                    <p className="text-muted-foreground">{t.rapporten.empty}</p>
                ) : (
                    <DataTable
                        href={page}
                        state={table}
                        data={rows}
                        columns={columns}
                        defaultSort={{ sort: 'datum', dir: 'desc' }}
                        filters={filters}
                        search={{ placeholder: t.rekening.search, label: t.rekening.search }}
                        caption={t.rapporten.caption(a.lines, year)}
                        count={t.rekening.count}
                    />
                )}
            </section>
        </Page>
    );
}
