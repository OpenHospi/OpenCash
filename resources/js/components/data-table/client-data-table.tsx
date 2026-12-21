// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { type RowData, type SortingState, useTable } from '@tanstack/react-table';
import { type ReactNode, useState } from 'react';
import { cn } from 'cn';

import { type DataTableColumn, features, render } from '@/components/data-table/data-table';
import {
    Table,
    TableBody,
    TableCaption,
    TableCell,
    TableFooter,
    TableHead,
    TableHeader,
    TableRow,
} from '@/components/ui/table';

// The order `table::natural` gives on the server: case and accents ignored, digits by their value.
const collator = new Intl.Collator('nl', { numeric: true, sensitivity: 'base' });

/** Orders two cell values: numbers by size, anything else as text in natural order, empty first. */
export function compareValues(one: unknown, other: unknown): number {
    if (typeof one === 'number' && typeof other === 'number') return one - other;
    return collator.compare(text(one), text(other));
}

const text = (value: unknown) =>
    typeof value === 'string' ? value : typeof value === 'number' || typeof value === 'boolean' ? String(value) : '';

interface Props<TData extends RowData> {
    /** Every row of the list; the table only sorts them. */
    data: TData[];
    columns: DataTableColumn<TData>[];
    /** The column the rows start sorted on; without one they keep the handler's order. */
    defaultSort?: { id: string; desc?: boolean };
    caption: string;
    /** Whether the caption shows under the table, such as the source of its figures. */
    captionVisible?: boolean;
    /** A stable key of a row, such as its id. */
    rowId?: (row: TData) => string;
    /** Classes of a row, such as muted text for an inactive one. */
    rowClassName?: (row: TData) => string | undefined;
    /**
     * Heads the rows with the same key, such as the rubriek of an account, while the table sorts on
     * `column`, which keeps those rows together.
     */
    group?: { column: string; key: (row: TData) => string; label: (key: string) => ReactNode };
    /** The rows of the table's footer, such as a total. */
    footer?: ReactNode;
}

/**
 * A data table for a short list the handler sends whole: the same header and rows as
 * {@link DataTable}, sorted in the browser by the column headers, without search, facets, paging
 * or URL state (#1300).
 */
export function ClientDataTable<TData extends RowData>({
    data,
    columns,
    defaultSort,
    caption,
    captionVisible = false,
    rowId,
    rowClassName,
    group,
    footer,
}: Props<TData>) {
    const [sorting, setSorting] = useState<SortingState>(
        defaultSort ? [{ id: defaultSort.id, desc: defaultSort.desc ?? false }] : [],
    );
    const table = useTable({
        features,
        columns,
        data,
        defaultColumn: { sortFn: (one, other, id) => compareValues(one.getValue(id), other.getValue(id)) },
        getRowId: rowId ? (row) => rowId(row) : undefined,
        enableSortingRemoval: false,
        state: { sorting },
        onSortingChange: setSorting,
    });
    const rows = table.getRowModel().rows;
    const grouped = group !== undefined && sorting[0]?.id === group.column;
    const chunks: { key: string; rows: typeof rows }[] = [];
    for (const row of rows) {
        const key = grouped ? group.key(row.original) : '';
        const last = chunks.at(-1);
        if (last?.key === key) last.rows.push(row);
        else chunks.push({ key, rows: [row] });
    }

    return (
        <div className="overflow-x-auto rounded-lg border">
            <Table>
                <TableCaption className={captionVisible ? undefined : 'sr-only'}>{caption}</TableCaption>
                <TableHeader className="bg-muted">
                    {table.getHeaderGroups().map((group) => (
                        <TableRow key={group.id}>
                            {group.headers.map((header) => (
                                <TableHead
                                    key={header.id}
                                    scope="col"
                                    aria-sort={
                                        header.column.getIsSorted() === 'asc'
                                            ? 'ascending'
                                            : header.column.getIsSorted() === 'desc'
                                              ? 'descending'
                                              : undefined
                                    }
                                    className={header.column.columnDef.meta?.className}
                                >
                                    {header.isPlaceholder
                                        ? null
                                        : render(header.column.columnDef.header, header.getContext())}
                                </TableHead>
                            ))}
                        </TableRow>
                    ))}
                </TableHeader>
                {chunks.map((chunk) => (
                    <TableBody key={chunk.key}>
                        {grouped && (
                            <TableRow className="bg-muted/50">
                                <TableHead scope="colgroup" colSpan={columns.length} className="font-semibold">
                                    {group.label(chunk.key)}
                                </TableHead>
                            </TableRow>
                        )}
                        {chunk.rows.map((row) => (
                            <TableRow key={row.id} className={rowClassName?.(row.original)}>
                                {row.getAllCells().map((cell) => {
                                    const meta = cell.column.columnDef.meta;
                                    return meta?.rowHeader ? (
                                        <TableHead
                                            key={cell.id}
                                            scope="row"
                                            className={cn('font-normal whitespace-normal', meta.className)}
                                        >
                                            {render(cell.column.columnDef.cell, cell.getContext())}
                                        </TableHead>
                                    ) : (
                                        <TableCell key={cell.id} className={cn('whitespace-normal', meta?.className)}>
                                            {render(cell.column.columnDef.cell, cell.getContext())}
                                        </TableCell>
                                    );
                                })}
                            </TableRow>
                        ))}
                    </TableBody>
                ))}
                {footer && <TableFooter>{footer}</TableFooter>}
            </Table>
        </div>
    );
}
