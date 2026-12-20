// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, usePage } from '@inertiajs/react';
import { ArrowDownIcon, ArrowUpIcon, HardDriveIcon } from 'lucide-react';
import { useState } from 'react';

import type { AdminPerson } from '@/components/admin-sidebar';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Empty, EmptyHeader, EmptyMedia, EmptyTitle } from '@/components/ui/empty';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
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
    median: number | null;
    outlierTimes: number;
    rows: StorageRow[];
}

type Column = 'name' | 'boekjaar' | 'documents' | 'storedBytes';

const compare: Record<Column, (a: StorageRow, b: StorageRow) => number> = {
    name: (a, b) => a.name.localeCompare(b.name),
    boekjaar: (a, b) => (a.startsOn ?? '').localeCompare(b.startsOn ?? ''),
    documents: (a, b) => a.documents - b.documents,
    storedBytes: (a, b) => a.storedBytes - b.storedBytes,
};

/** The storage each vereniging's documents take per boekjaar, with the median and a mark far above it. */
export default function Opslag({ base, admin, pendingCount, logoCount, median, outlierTimes, rows }: Props) {
    const t = useMessages();
    const a = t.admin;
    const format = useFormat();
    const { locale } = usePage().props;
    const [sort, setSort] = useState<{ column: Column; descending: boolean }>({
        column: 'storedBytes',
        descending: true,
    });
    const megabytes = new Intl.NumberFormat(locale, { style: 'unit', unit: 'megabyte', maximumFractionDigits: 1 });
    const size = (bytes: number) => megabytes.format(bytes / 1_000_000);
    const sorted = [...rows].sort((x, y) => (sort.descending ? -1 : 1) * compare[sort.column](x, y));
    const columns: { column: Column; label: string; numeric: boolean }[] = [
        { column: 'name', label: t.common.name, numeric: false },
        { column: 'boekjaar', label: a.storageBoekjaar, numeric: false },
        { column: 'documents', label: a.documents, numeric: true },
        { column: 'storedBytes', label: a.storageSize, numeric: true },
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
            {rows.length === 0 ? (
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
                    <div className="overflow-x-auto rounded-lg border">
                        <Table>
                            <TableCaption className="sr-only">{a.storageCaption}</TableCaption>
                            <TableHeader className="bg-muted">
                                <TableRow>
                                    {columns.map(({ column, label, numeric }) => {
                                        const active = sort.column === column;
                                        return (
                                            <TableHead
                                                key={column}
                                                scope="col"
                                                className={numeric ? 'text-right' : undefined}
                                                aria-sort={
                                                    active ? (sort.descending ? 'descending' : 'ascending') : undefined
                                                }
                                            >
                                                <Button
                                                    variant="ghost"
                                                    size="sm"
                                                    className="-mx-2"
                                                    aria-label={a.storageSort(label)}
                                                    onClick={() =>
                                                        setSort({
                                                            column,
                                                            descending: active ? !sort.descending : numeric,
                                                        })
                                                    }
                                                >
                                                    {label}
                                                    {active &&
                                                        (sort.descending ? (
                                                            <ArrowDownIcon aria-hidden />
                                                        ) : (
                                                            <ArrowUpIcon aria-hidden />
                                                        ))}
                                                </Button>
                                            </TableHead>
                                        );
                                    })}
                                </TableRow>
                            </TableHeader>
                            <TableBody>
                                {sorted.map((row) => (
                                    <TableRow key={`${row.verenigingId}-${row.boekjaarId ?? 'none'}`}>
                                        <TableHead scope="row" className="font-normal whitespace-normal">
                                            <Link
                                                href={`${base}/verenigingen/${row.verenigingId}`}
                                                className="font-medium underline-offset-4 hover:underline"
                                            >
                                                {row.name}
                                            </Link>
                                        </TableHead>
                                        <TableCell>
                                            {row.startsOn && row.endsOn
                                                ? `${format.date(row.startsOn)} – ${format.date(row.endsOn)}`
                                                : a.storageNoBoekjaar}
                                        </TableCell>
                                        <TableCell className="text-right tabular-nums">{row.documents}</TableCell>
                                        <TableCell className="text-right tabular-nums">
                                            <span className="inline-flex items-center justify-end gap-2">
                                                {row.outlier && (
                                                    <Badge variant="destructive">
                                                        {a.storageOutlier(outlierTimes)}
                                                    </Badge>
                                                )}
                                                {size(row.storedBytes)}
                                            </span>
                                        </TableCell>
                                    </TableRow>
                                ))}
                            </TableBody>
                        </Table>
                    </div>
                </>
            )}
        </AdminLayout>
    );
}
