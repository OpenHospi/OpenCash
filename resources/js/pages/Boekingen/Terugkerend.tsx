// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, router } from '@inertiajs/react';
import { PlusIcon, RepeatIcon, SquareIcon } from 'lucide-react';

import { ClientDataTable } from '@/components/data-table/client-data-table';
import { DataTableColumnHeader } from '@/components/data-table/column-header';
import type { DataTableColumn } from '@/components/data-table/data-table';
import { Page } from '@/components/page';
import { RowActions, rowActionsCell } from '@/components/row-actions';
import { Badge } from '@/components/ui/badge';
import { buttonVariants } from '@/components/ui/button';
import { Empty, EmptyHeader, EmptyMedia, EmptyTitle } from '@/components/ui/empty';
import { useFormat, useMessages } from '@/lang';
import type { Messages } from '@/lang/nl';

/** A recurring booking as the server describes it. */
export interface Recurring {
    id: number;
    kind: keyof Messages['newBooking']['kinds'];
    description: string | null;
    /** The amount of each booking, or null when the form has none. */
    cents: number | null;
    interval: keyof Messages['recurring']['intervals'];
    /** The date of the next booking. */
    next: string;
    ends: string | null;
    /** Whether a booking is still to come. */
    running: boolean;
    iban: string | null;
}

/** Lists the recurring bookings; Te verwerken proposes each on its due date (#604). */
export default function Terugkerend({ recurring }: { recurring: Recurring[] }) {
    const t = useMessages();
    const r = t.recurring;
    const { date, money } = useFormat();
    const name = (item: Recurring) => item.description ?? t.newBooking.kinds[item.kind];
    const columns: DataTableColumn<Recurring>[] = [
        {
            id: 'omschrijving',
            accessorFn: name,
            header: ({ column }) => <DataTableColumnHeader column={column} title={t.common.description} />,
            cell: ({ row }) => {
                const item = row.original;
                return (
                    <>
                        <div className="flex flex-wrap items-center gap-2">
                            <span className="font-medium">{name(item)}</span>
                            {!item.running && <Badge variant="outline">{r.ended}</Badge>}
                        </div>
                        <div className="text-muted-foreground">
                            {[t.newBooking.kinds[item.kind], item.ends && r.until(date(item.ends)), item.iban]
                                .filter(Boolean)
                                .join(' · ')}
                        </div>
                    </>
                );
            },
        },
        {
            id: 'interval',
            accessorFn: (item) => r.intervals[item.interval],
            header: ({ column }) => <DataTableColumnHeader column={column} title={r.interval} />,
            meta: { className: 'hidden sm:table-cell' },
        },
        {
            id: 'volgende',
            // An ended booking has no next date; it sorts as empty.
            accessorFn: (item) => (item.running ? item.next : null),
            header: ({ column }) => <DataTableColumnHeader column={column} title={r.next} />,
            cell: ({ row }) => (row.original.running ? date(row.original.next) : ''),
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
                        {
                            label: r.stop,
                            icon: SquareIcon,
                            destructive: true,
                            onSelect: () =>
                                router.delete(`/boekingen/terugkerend/${row.original.id}`, { preserveScroll: true }),
                        },
                    ]}
                />
            ),
        },
    ];

    return (
        <Page
            title={t.navigation.terugkerend}
            crumbs={[{ label: t.navigation.boekingen, href: '/boekingen' }]}
            action={
                <Link href="/boekingen/nieuw" className={buttonVariants()}>
                    <PlusIcon data-icon="inline-start" />
                    {t.boekingen.new}
                </Link>
            }
        >
            {recurring.length === 0 ? (
                <Empty className="border border-dashed">
                    <EmptyHeader>
                        <EmptyMedia variant="icon">
                            <RepeatIcon />
                        </EmptyMedia>
                        <EmptyTitle>{r.none}</EmptyTitle>
                    </EmptyHeader>
                </Empty>
            ) : (
                <ClientDataTable data={recurring} columns={columns} caption={t.navigation.terugkerend} />
            )}
        </Page>
    );
}
