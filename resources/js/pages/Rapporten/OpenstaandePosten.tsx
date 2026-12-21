// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, router } from '@inertiajs/react';

import { ClientDataTable } from '@/components/data-table/client-data-table';
import { DataTableColumnHeader } from '@/components/data-table/column-header';
import type { DataTableColumn } from '@/components/data-table/data-table';
import { DatePicker } from '@/components/DatePicker';
import { ExportMenu } from '@/components/export-menu';
import { Page } from '@/components/page';
import { TableCell, TableHead, TableRow } from '@/components/ui/table';
import { useFormat, useMessages } from '@/lang';

/** A relatie with something open, or with `relatie` null the lines without one (Overig). */
interface Line {
    relatie: number | null;
    name: string | null;
    receivable: number;
    payable: number;
}

interface Props {
    /** The date the list holds, as an ISO date. */
    datum: string;
    lines: Line[];
    total: { receivable: number; payable: number };
}

/** Who owes the vereniging and whom it owes on a date, per relatie, with the totals the server computed (#963). */
export default function OpenstaandePosten({ datum, lines, total }: Props) {
    const t = useMessages();
    const r = t.relaties;
    const { money } = useFormat();
    const amount = (cents: number) => (cents === 0 ? '' : money(cents));
    const href = `/rapporten/openstaande-posten?datum=${datum}`;
    const columns: DataTableColumn<Line>[] = [
        {
            id: 'naam',
            accessorFn: (line) => line.name ?? r.overig,
            header: ({ column }) => <DataTableColumnHeader column={column} title={r.name} />,
            cell: ({ row }) =>
                row.original.relatie === null ? (
                    r.overig
                ) : (
                    <Link href={`/relaties/${row.original.relatie}`} className="hover:underline">
                        {row.original.name}
                    </Link>
                ),
            meta: { rowHeader: true },
        },
        {
            id: 'te-ontvangen',
            accessorKey: 'receivable',
            header: ({ column }) => (
                <DataTableColumnHeader column={column} title={r.receivable} className="justify-end" />
            ),
            cell: ({ row }) => amount(row.original.receivable),
            meta: { className: 'text-right tabular-nums' },
        },
        {
            id: 'te-betalen',
            accessorKey: 'payable',
            header: ({ column }) => <DataTableColumnHeader column={column} title={r.payable} className="justify-end" />,
            cell: ({ row }) => amount(row.original.payable),
            meta: { className: 'text-right tabular-nums' },
        },
    ];

    return (
        <Page
            title={t.navigation.openstaandePosten}
            crumbs={[{ label: t.navigation.rapporten }]}
            action={<ExportMenu href={href} />}
            filters={
                <div className="w-full sm:w-64">
                    <DatePicker
                        key={datum}
                        name="datum"
                        label={t.rapporten.onDate}
                        defaultValue={datum}
                        onValue={(value) => router.get('/rapporten/openstaande-posten', { datum: value })}
                    />
                </div>
            }
        >
            {lines.length === 0 ? (
                <p className="text-sm text-muted-foreground">{t.rapporten.nothingOpen}</p>
            ) : (
                <ClientDataTable
                    data={lines}
                    columns={columns}
                    caption={`${t.navigation.openstaandePosten}, ${datum}`}
                    rowId={(line) => String(line.relatie ?? 'overig')}
                    footer={
                        <TableRow>
                            <TableHead scope="row">{t.common.total}</TableHead>
                            <TableCell className="text-right tabular-nums">{money(total.receivable)}</TableCell>
                            <TableCell className="text-right tabular-nums">{money(total.payable)}</TableCell>
                        </TableRow>
                    }
                />
            )}
        </Page>
    );
}
