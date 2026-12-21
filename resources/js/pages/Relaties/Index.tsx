// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { ContactIcon, PlusIcon } from 'lucide-react';

import { DataTableColumnHeader } from '@/components/data-table/column-header';
import { DataTable, type DataTableColumn } from '@/components/data-table/data-table';
import { type FacetFilter, narrowed, type TableState } from '@/components/data-table/state';
import { Page } from '@/components/page';
import { type RelatieKind, RelatieDialog } from '@/components/relatie-dialog';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Empty, EmptyHeader, EmptyMedia, EmptyTitle } from '@/components/ui/empty';
import { TableCell, TableRow } from '@/components/ui/table';
import { useFormat, useMessages } from '@/lang';

/** What a relatie owes the vereniging and what the vereniging owes it, in cents. */
export interface Open {
    receivable: number;
    payable: number;
}

/** A relatie with its open items today. */
interface Listed extends Open {
    id: number;
    name: string;
    kind: RelatieKind;
    inactive: boolean;
}

interface Props {
    rows: Listed[];
    /** The open items of the lines without a relatie, on the last page of the whole list. */
    overig: Open | null;
    table: TableState;
    canConfigure: boolean;
}

const RELATIES = '/relaties';
const KINDS: RelatieKind[] = ['lid', 'leverancier', 'sponsor', 'overig'];
const AMOUNT = 'text-right tabular-nums';

/** Lists the members, suppliers and sponsors with what each owes and is owed today (#973). */
export default function Index({ rows, overig, table, canConfigure }: Props) {
    const t = useMessages();
    const r = t.relaties;
    const { money } = useFormat();
    const amount = (cents: number) => (cents === 0 ? '' : money(cents));
    const filters: FacetFilter[] = [
        { name: 'soort', title: r.kind, options: KINDS.map((kind) => ({ value: kind, label: r.kinds[kind] })) },
        {
            name: 'openstaand',
            title: r.open,
            options: (['te-ontvangen', 'te-betalen'] as const).map((value) => ({
                value,
                label: r.openstaand[value],
            })),
        },
        {
            name: 'status',
            title: r.status,
            options: (['actief', 'inactief'] as const).map((value) => ({ value, label: r.statuses[value] })),
            defaults: ['actief'],
        },
    ];
    const columns: DataTableColumn<Listed>[] = [
        {
            id: 'naam',
            accessorKey: 'name',
            header: ({ column }) => <DataTableColumnHeader column={column} title={r.name} />,
            cell: ({ row }) => (
                <span className="inline-flex flex-wrap items-center gap-2">
                    {row.original.name}
                    {row.original.inactive && <Badge variant="outline">{r.inactive}</Badge>}
                </span>
            ),
        },
        {
            id: 'soort',
            accessorKey: 'kind',
            header: ({ column }) => <DataTableColumnHeader column={column} title={r.kind} />,
            cell: ({ row }) => r.kinds[row.original.kind],
            meta: { className: 'hidden sm:table-cell' },
        },
        {
            id: 'te-ontvangen',
            accessorKey: 'receivable',
            header: ({ column }) => (
                <DataTableColumnHeader column={column} title={r.receivable} className="justify-end" />
            ),
            cell: ({ row }) => amount(row.original.receivable),
            meta: { className: AMOUNT },
        },
        {
            id: 'te-betalen',
            accessorKey: 'payable',
            header: ({ column }) => <DataTableColumnHeader column={column} title={r.payable} className="justify-end" />,
            cell: ({ row }) => amount(row.original.payable),
            meta: { className: AMOUNT },
        },
    ];
    // Without a search or a facet, the status counts hold every relatie, inactive ones too.
    const empty =
        overig === null &&
        !narrowed(table, filters) &&
        Object.values(table.facets.status?.counts ?? {}).every((count) => count === 0);

    return (
        <Page
            title={t.navigation.relaties}
            action={
                canConfigure && (
                    <RelatieDialog
                        trigger={
                            <Button>
                                <PlusIcon data-icon="inline-start" />
                                {r.add}
                            </Button>
                        }
                    />
                )
            }
        >
            {empty ? (
                <Empty className="border border-dashed">
                    <EmptyHeader>
                        <EmptyMedia variant="icon">
                            <ContactIcon />
                        </EmptyMedia>
                        <EmptyTitle>{r.none}</EmptyTitle>
                    </EmptyHeader>
                </Empty>
            ) : (
                <DataTable
                    href={RELATIES}
                    state={table}
                    data={rows}
                    columns={columns}
                    defaultSort={{ sort: 'naam', dir: 'asc' }}
                    filters={filters}
                    search={{ placeholder: r.search, label: r.searchLabel }}
                    caption={t.navigation.relaties}
                    count={r.count}
                    rowHref={(relatie) => `${RELATIES}/${relatie.id}`}
                    after={
                        overig && (
                            <TableRow>
                                <TableCell className="text-muted-foreground">{r.overig}</TableCell>
                                <TableCell className="hidden sm:table-cell" />
                                <TableCell className={AMOUNT}>{amount(overig.receivable)}</TableCell>
                                <TableCell className={AMOUNT}>{amount(overig.payable)}</TableCell>
                            </TableRow>
                        )
                    }
                />
            )}
        </Page>
    );
}
