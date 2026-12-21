// SPDX-FileCopyrightText: shadcn
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, router } from '@inertiajs/react';
import {
    type CellData,
    type ColumnDef,
    createSortedRowModel,
    functionalUpdate,
    type ReactTable,
    type RowData,
    rowPaginationFeature,
    rowSortingFeature,
    tableFeatures,
    type TableFeatures,
    type TableState as TanStackState,
    useTable,
} from '@tanstack/react-table';
import { type ReactNode, useCallback } from 'react';
import { cn } from 'cn';

import { DataTablePagination } from '@/components/data-table/pagination';
import {
    type FacetFilter,
    narrowed,
    type TableChange,
    type TableState,
    tableHref,
} from '@/components/data-table/state';
import { DataTableToolbar } from '@/components/data-table/toolbar';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useMessages } from '@/lang';

declare module '@tanstack/react-table' {
    // The classes a column's header and cells carry, to align amounts or hide a column on a phone.
    interface ColumnMeta<TFeatures extends TableFeatures, TData extends RowData, TValue extends CellData = CellData> {
        className?: string;
        /** Whether the column's cells head their rows (`<th scope="row">`), such as a name. */
        rowHeader?: boolean;
    }
}

/**
 * The TanStack features of every data table: sorting and paging, done by the server in a
 * {@link DataTable} and sorting in the browser in a `ClientDataTable`.
 */
export const features = tableFeatures({
    rowSortingFeature,
    rowPaginationFeature,
    sortedRowModel: createSortedRowModel(),
});

/**
 * Renders a column's header or cell template. Calling it, where TanStack's `FlexRender` mounts it as a
 * component, keeps the state of a cell (an open row dialog) when the page builds its columns again.
 */
export function render<TProps extends object>(
    template: string | ((props: TProps) => ReactNode) | undefined,
    props: TProps,
): ReactNode {
    return typeof template === 'function' ? template(props) : template;
}

/** A column of a data table; its `id` is the value the server sorts on. */
export type DataTableColumn<TData extends RowData> = ColumnDef<typeof features, TData>;

/** The TanStack table a data table drives. */
export type DataTableInstance<TData extends RowData> = ReactTable<
    typeof features,
    TData,
    TanStackState<typeof features>
>;

interface Props<TData extends RowData> {
    /** The list's own URL, with the query every change keeps, such as the boekjaar. */
    href: string;
    /** The `table` prop of the handler. */
    state: TableState;
    /** The `rows` prop of the handler: the rows of this page. */
    data: TData[];
    columns: DataTableColumn<TData>[];
    /** The column and the direction the server sorts on when the query names none. */
    defaultSort: { sort: string; dir: 'asc' | 'desc' };
    filters: FacetFilter[];
    search: { placeholder: string; label: string };
    caption: string;
    /** The total of the whole list, with its noun. */
    count: (total: number) => string;
    /** The page a row opens; the whole row is the link. */
    rowHref?: (row: TData) => string;
    /** The name of a row's link, when its first cell does not say what it opens. */
    rowLabel?: (row: TData) => string;
    /** Rows before the rows of the page, such as the saldo they start from. */
    before?: ReactNode;
    /** Rows after the rows of the page, such as a total. */
    after?: ReactNode;
    /** Classes of a row, such as muted text for a corrected line. */
    rowClassName?: (row: TData) => string | undefined;
    /** Controls of the page's own next to the facets, such as a date range kept in `href`. */
    controls?: ReactNode;
    /** Whether those controls narrow the table, so "Wis filters" shows. */
    controlsActive?: boolean;
    /** The URL "Wis filters" starts from: `href` without the controls' query. */
    resetHref?: string;
}

/**
 * A paged data table whose search, sort, facets and page live in the URL and are applied by the
 * server (#1285), after shadcn/ui's data table on TanStack Table.
 *
 * The handler renders `rows` and `table` with `src/http/table.rs`. A column with `enableSorting`
 * gets a {@link DataTableColumnHeader} whose menu sorts it; its `id` is the server's sort value.
 * Every facet of the handler is one {@link FacetFilter}, its `name` the query parameter. Every
 * change visits the new URL, so a reload or a shared link shows the same rows.
 */
export function DataTable<TData extends RowData>({
    href,
    state,
    data,
    columns,
    defaultSort,
    filters,
    search,
    caption,
    count,
    rowHref,
    rowLabel,
    before,
    after,
    rowClassName,
    controls,
    controlsActive = false,
    resetHref = href,
}: Props<TData>) {
    const t = useMessages().table;
    const visit = useCallback(
        (change: TableChange, from: string = href) =>
            router.get(
                tableHref(from, state, filters, defaultSort, change),
                {},
                {
                    preserveScroll: true,
                    preserveState: true,
                    replace: true,
                },
            ),
        [href, state, filters, defaultSort],
    );
    const sorting = [{ id: state.query.sort, desc: state.query.dir === 'desc' }];
    const pagination = { pageIndex: state.page.current - 1, pageSize: state.page.perPage };
    const table = useTable({
        features,
        columns,
        data,
        rowCount: state.page.total,
        manualSorting: true,
        manualPagination: true,
        enableSortingRemoval: false,
        state: { sorting, pagination },
        onSortingChange: (updater) => {
            const [sort] = functionalUpdate(updater, sorting);
            if (sort) visit({ sort: sort.id, dir: sort.desc ? 'desc' : 'asc' });
        },
        onPaginationChange: (updater) => {
            const next = functionalUpdate(updater, pagination);
            visit(next.pageSize === pagination.pageSize ? { page: next.pageIndex + 1 } : { perPage: next.pageSize });
        },
    });

    return (
        <div className="flex flex-col gap-4">
            <DataTableToolbar
                state={state}
                filters={filters}
                search={search}
                narrowed={controlsActive || narrowed(state, filters)}
                onChange={visit}
                onReset={(change) => visit(change, resetHref)}
                controls={controls}
            />
            <div className="overflow-x-auto rounded-lg border">
                <Table>
                    <TableCaption className="sr-only">{caption}</TableCaption>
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
                    <TableBody>
                        {before}
                        {table.getRowModel().rows.map((row) => {
                            const target = rowHref?.(row.original);
                            return (
                                <TableRow
                                    key={row.id}
                                    className={cn(
                                        target && 'relative cursor-pointer has-focus-visible:bg-muted/50',
                                        rowClassName?.(row.original),
                                    )}
                                >
                                    {row.getAllCells().map((cell, place) => (
                                        <TableCell
                                            key={cell.id}
                                            className={cn('whitespace-normal', cell.column.columnDef.meta?.className)}
                                        >
                                            {target && place === 0 ? (
                                                <Link
                                                    href={target}
                                                    aria-label={rowLabel?.(row.original)}
                                                    className="font-medium underline-offset-4 outline-none after:absolute after:inset-0 hover:underline focus-visible:underline focus-visible:after:ring-2 focus-visible:after:ring-ring focus-visible:after:ring-inset"
                                                >
                                                    {render(cell.column.columnDef.cell, cell.getContext())}
                                                </Link>
                                            ) : (
                                                render(cell.column.columnDef.cell, cell.getContext())
                                            )}
                                        </TableCell>
                                    ))}
                                </TableRow>
                            );
                        })}
                        {data.length === 0 && (
                            <TableRow>
                                <TableCell colSpan={columns.length} className="h-24 text-center text-muted-foreground">
                                    {t.noResults}
                                </TableCell>
                            </TableRow>
                        )}
                        {after}
                    </TableBody>
                </Table>
            </div>
            <DataTablePagination table={table} count={count(state.page.total)} />
        </div>
    );
}
