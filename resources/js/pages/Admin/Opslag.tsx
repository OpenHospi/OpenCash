// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { usePage } from '@inertiajs/react';
import { HardDriveIcon } from 'lucide-react';

import type { AdminPerson } from '@/components/admin-sidebar';
import { DataTableColumnHeader } from '@/components/data-table/column-header';
import { DataTable, type DataTableColumn } from '@/components/data-table/data-table';
import { narrowed, type TableState } from '@/components/data-table/state';
import { Badge } from '@/components/ui/badge';
import { Empty, EmptyHeader, EmptyMedia, EmptyTitle } from '@/components/ui/empty';
import { AdminLayout } from '@/layouts/AdminLayout';
import { useFormat, useMessages } from '@/lang';

/** The storage of one vereniging's documents in one boekjaar: a count and a size, nothing else. */
interface StorageRow {
    verenigingId: number;
    name: string;
    boekjaarId: number | null;
    startsOn: string | null;
    endsOn: string | null;
    documents: number;
    storedBytes: number;
    outlier: boolean;
}

interface Props {
    base: string;
    admin: AdminPerson;
    pendingCount: number;
    logoCount: number;
    /** The median over every row, not only the page's. */
    median: number | null;
    outlierTimes: number;
    rows: StorageRow[];
    table: TableState;
}

/** The storage each vereniging's documents take per boekjaar as a data table, with the median and a mark far above it (#1300). */
export default function Opslag({ base, admin, pendingCount, logoCount, median, outlierTimes, rows, table }: Props) {
    const t = useMessages();
    const a = t.admin;
    const format = useFormat();
    const { url, props } = usePage();
    const { locale } = props;
    const megabytes = new Intl.NumberFormat(locale, { style: 'unit', unit: 'megabyte', maximumFractionDigits: 1 });
    const size = (bytes: number) => megabytes.format(bytes / 1_000_000);
    const columns: DataTableColumn<StorageRow>[] = [
        {
            id: 'naam',
            accessorKey: 'name',
            header: ({ column }) => <DataTableColumnHeader column={column} title={t.common.name} />,
            cell: ({ row }) => row.original.name,
        },
        {
            id: 'boekjaar',
            accessorKey: 'startsOn',
            header: ({ column }) => <DataTableColumnHeader column={column} title={a.storageBoekjaar} />,
            cell: ({ row }) =>
                row.original.startsOn && row.original.endsOn
                    ? `${format.date(row.original.startsOn)} – ${format.date(row.original.endsOn)}`
                    : a.storageNoBoekjaar,
            meta: { className: 'hidden sm:table-cell' },
        },
        {
            id: 'documenten',
            accessorKey: 'documents',
            header: ({ column }) => (
                <DataTableColumnHeader column={column} title={a.documents} className="justify-end" />
            ),
            cell: ({ row }) => row.original.documents,
            meta: { className: 'hidden text-right tabular-nums md:table-cell' },
        },
        {
            id: 'opslag',
            accessorKey: 'storedBytes',
            header: ({ column }) => (
                <DataTableColumnHeader column={column} title={a.storageSize} className="justify-end" />
            ),
            cell: ({ row }) => (
                <span className="inline-flex flex-col items-end gap-1 whitespace-nowrap sm:flex-row sm:items-center sm:gap-2">
                    {row.original.outlier && <Badge variant="destructive">{a.storageOutlier(outlierTimes)}</Badge>}
                    {size(row.original.storedBytes)}
                </span>
            ),
            meta: { className: 'text-right tabular-nums' },
        },
    ];

    return (
        <AdminLayout
            title={a.storage}
            base={base}
            admin={admin}
            pendingCount={pendingCount}
            logoCount={logoCount}
            section="opslag"
        >
            {table.page.total === 0 && !narrowed(table, []) ? (
                <Empty className="border border-dashed">
                    <EmptyHeader>
                        <EmptyMedia variant="icon">
                            <HardDriveIcon />
                        </EmptyMedia>
                        <EmptyTitle>{a.storageEmpty}</EmptyTitle>
                    </EmptyHeader>
                </Empty>
            ) : (
                <>
                    {median !== null && (
                        <p className="text-sm text-muted-foreground">{a.storageMedian(size(median))}</p>
                    )}
                    <DataTable
                        href={url.split('?')[0]}
                        state={table}
                        data={rows}
                        columns={columns}
                        defaultSort={{ sort: 'opslag', dir: 'desc' }}
                        filters={[]}
                        search={{ placeholder: a.searchName, label: a.searchName }}
                        caption={a.storageCaption}
                        count={a.storageCount}
                        rowHref={(row) => `${base}/verenigingen/${row.verenigingId}`}
                    />
                </>
            )}
        </AdminLayout>
    );
}
