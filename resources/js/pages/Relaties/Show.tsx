// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, router } from '@inertiajs/react';
import { PaperclipIcon, PencilIcon, UserXIcon } from 'lucide-react';

import { DataTableColumnHeader } from '@/components/data-table/column-header';
import { DataTable, type DataTableColumn } from '@/components/data-table/data-table';
import type { FacetFilter, TableState } from '@/components/data-table/state';
import { FormDialog } from '@/components/form-dialog';
import { Page } from '@/components/page';
import { type RelatieFields, RelatieDialog } from '@/components/relatie-dialog';
import { Badge } from '@/components/ui/badge';
import { Button, buttonVariants } from '@/components/ui/button';
import { Card, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { TableCell, TableHead, TableRow } from '@/components/ui/table';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip';
import { useFormat, useMessages } from '@/lang';
import type { Open } from '@/pages/Relaties/Index';

/** A line of the relatie's history. */
interface Line {
    entry: number | null;
    /** The number of its entry in its boekjaar, as "2026-0042"; null for a line of the XAF. */
    number: string | null;
    date: string;
    description: string;
    /** The account as "1300 Debiteuren", or null for one no longer in the chart. */
    account: string | null;
    /** Cents, debit positive and credit negative. */
    cents: number;
    /** The saldo of the relatie after this line, in cents, as the server summed it. */
    saldo: number;
    /** The documents of its entry, by id and file name. */
    documents: { id: number; name: string }[];
}

interface Props {
    relatie: RelatieFields & { inactive: boolean; member: boolean; memberNumber: string | null };
    open: Open;
    rows: Line[];
    table: TableState;
    /** The debit, the credit and the debit minus the credit of every line the table keeps, in cents. */
    totals: { debit: number; credit: number; net: number };
    /** The boekjaren that hold a line of the relatie, the newest first. */
    years: { id: number; label: string }[];
    /** The accounts its lines are on, as "1300 Debiteuren". */
    accounts: { id: number; label: string }[];
    canConfigure: boolean;
}

const AMOUNT = 'text-right tabular-nums';

/** Shows a relatie with what it owes and is owed today and every line that names it (#973). */
export default function Show({ relatie, open, rows, table, totals, years, accounts, canConfigure }: Props) {
    const t = useMessages();
    const r = t.relaties;
    const n = t.newBooking;
    const { date, money, signed } = useFormat();
    const href = `/relaties/${relatie.id}`;
    const figures = [
        { label: r.receivable, value: money(open.receivable) },
        { label: r.payable, value: money(open.payable) },
    ];
    const option = (item: { id: number; label: string }) => ({ value: String(item.id), label: item.label });
    const filters: FacetFilter[] = [
        { name: 'boekjaar', title: r.boekjaar, options: years.map(option) },
        { name: 'rekening', title: n.account, options: accounts.map(option) },
    ];
    const columns: DataTableColumn<Line>[] = [
        {
            id: 'datum',
            accessorKey: 'date',
            header: ({ column }) => <DataTableColumnHeader column={column} title={t.common.date} />,
            cell: ({ row }) => date(row.original.date),
            meta: { className: 'w-32 tabular-nums' },
        },
        {
            id: 'omschrijving',
            accessorKey: 'description',
            header: t.common.description,
            enableSorting: false,
            cell: ({ row }) => {
                const line = row.original;
                return (
                    <div className="flex items-center gap-1">
                        {line.entry === null ? (
                            line.description
                        ) : (
                            <Link href={`/boekingen/${line.entry}`} className="underline-offset-4 hover:underline">
                                {line.description}
                            </Link>
                        )}
                        {line.documents.map((document) => (
                            <Tooltip key={document.id}>
                                <TooltipTrigger
                                    render={
                                        <a
                                            href={`/documenten/${document.id}/bestand`}
                                            target="_blank"
                                            rel="noopener"
                                            className={buttonVariants({ variant: 'ghost', size: 'icon-sm' })}
                                            aria-label={r.document(document.name)}
                                        />
                                    }
                                >
                                    <PaperclipIcon />
                                </TooltipTrigger>
                                <TooltipContent>{document.name}</TooltipContent>
                            </Tooltip>
                        ))}
                    </div>
                );
            },
        },
        {
            id: 'rekening',
            accessorKey: 'account',
            header: n.account,
            enableSorting: false,
            cell: ({ row }) => row.original.account,
            meta: { className: 'hidden md:table-cell' },
        },
        {
            id: 'debet',
            header: n.debit,
            enableSorting: false,
            cell: ({ row }) => (row.original.cents > 0 ? money(row.original.cents) : ''),
            meta: { className: `hidden sm:table-cell ${AMOUNT}` },
        },
        {
            id: 'credit',
            header: n.credit,
            enableSorting: false,
            cell: ({ row }) => (row.original.cents < 0 ? money(-row.original.cents) : ''),
            meta: { className: `hidden sm:table-cell ${AMOUNT}` },
        },
        {
            id: 'bedrag',
            header: t.common.amount,
            enableSorting: false,
            cell: ({ row }) => signed(row.original.cents),
            meta: { className: `sm:hidden ${AMOUNT}` },
        },
        {
            id: 'saldo',
            header: r.saldo,
            enableSorting: false,
            cell: ({ row }) => signed(row.original.saldo),
            meta: { className: `hidden md:table-cell ${AMOUNT}` },
        },
    ];

    return (
        <Page
            title={relatie.name}
            personal
            crumbs={[{ label: t.navigation.relaties, href: '/relaties' }]}
            line={[r.kinds[relatie.kind], relatie.memberNumber && r.memberNumber(relatie.memberNumber), relatie.iban]
                .filter(Boolean)
                .join(' · ')}
            action={
                canConfigure && (
                    <div className="flex flex-wrap gap-2">
                        <RelatieDialog
                            relatie={relatie}
                            trigger={
                                <Button variant="outline">
                                    <PencilIcon data-icon="inline-start" />
                                    {r.edit}
                                </Button>
                            }
                        />
                        <FormDialog
                            trigger={
                                <Button variant="outline">
                                    <UserXIcon data-icon="inline-start" />
                                    {r.forget}
                                </Button>
                            }
                            title={r.forget}
                            line={r.forgetLine}
                            submit={r.forget}
                            onSubmit={() => router.delete(href, { preserveScroll: true })}
                        />
                    </div>
                )
            }
        >
            {relatie.inactive && (
                <Badge variant="outline" className="self-start">
                    {r.inactive}
                </Badge>
            )}
            <div className="grid max-w-2xl grid-cols-2 gap-2 sm:gap-4">
                {figures.map((figure) => (
                    <Card key={figure.label} size="sm">
                        <CardHeader>
                            <CardDescription>{figure.label}</CardDescription>
                            <CardTitle className="text-base font-semibold tabular-nums sm:text-2xl">
                                {figure.value}
                            </CardTitle>
                        </CardHeader>
                    </Card>
                ))}
            </div>
            <h2 className="text-lg font-semibold">{r.history}</h2>
            {years.length === 0 ? (
                <p className="text-muted-foreground">{r.noHistory}</p>
            ) : (
                <DataTable
                    href={href}
                    state={table}
                    data={rows}
                    columns={columns}
                    defaultSort={{ sort: 'datum', dir: 'asc' }}
                    filters={filters}
                    search={{ placeholder: r.searchLines, label: r.searchLines }}
                    caption={r.history}
                    count={r.lineCount}
                    after={
                        rows.length > 0 && (
                            <TableRow className="bg-muted/50 font-medium">
                                <TableHead scope="row" colSpan={2} className="md:hidden">
                                    {r.total}
                                </TableHead>
                                <TableHead scope="row" colSpan={3} className="hidden md:table-cell">
                                    {r.total}
                                </TableHead>
                                <TableCell className={`hidden sm:table-cell ${AMOUNT}`}>
                                    {money(totals.debit)}
                                </TableCell>
                                <TableCell className={`hidden sm:table-cell ${AMOUNT}`}>
                                    {money(totals.credit)}
                                </TableCell>
                                <TableCell className={`sm:hidden ${AMOUNT}`}>{signed(totals.net)}</TableCell>
                                <TableCell className="hidden md:table-cell" />
                            </TableRow>
                        )
                    }
                />
            )}
        </Page>
    );
}
