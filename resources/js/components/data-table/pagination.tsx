// SPDX-FileCopyrightText: shadcn
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import type { RowData } from '@tanstack/react-table';
import { ChevronLeftIcon, ChevronRightIcon, ChevronsLeftIcon, ChevronsRightIcon } from 'lucide-react';

import type { DataTableInstance } from '@/components/data-table/data-table';
import { Button } from '@/components/ui/button';
import { Field, FieldLabel } from '@/components/ui/field';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { useMessages } from '@/lang';

const SIZES = ['25', '50', '100'];

interface Props<TData extends RowData> {
    table: DataTableInstance<TData>;
    /** The rows of the whole list, with its noun ("120 relaties"). */
    count: string;
}

// The pagination of shadcn/ui's Tasks example, with the total count in place of the selection.
/** The total, the page size and the buttons to the first, previous, next and last page. */
export function DataTablePagination<TData extends RowData>({ table, count }: Props<TData>) {
    const t = useMessages().table;
    const { pageIndex, pageSize } = table.state.pagination;
    const items = SIZES.map((size) => ({ value: size, label: size }));

    return (
        <div className="flex flex-col gap-3 px-2 sm:flex-row sm:items-center sm:justify-between">
            <p className="text-sm text-muted-foreground">{count}</p>
            <div className="flex flex-wrap items-center gap-x-6 gap-y-3">
                <Field orientation="horizontal" className="w-auto">
                    <FieldLabel htmlFor="per-page" className="text-sm font-medium whitespace-nowrap">
                        {t.perPage}
                    </FieldLabel>
                    <Select
                        value={String(pageSize)}
                        items={items}
                        onValueChange={(value: string | null) => value && table.setPageSize(Number(value))}
                    >
                        <SelectTrigger id="per-page" size="sm" className="w-20">
                            <SelectValue />
                        </SelectTrigger>
                        <SelectContent side="top">
                            {items.map((item) => (
                                <SelectItem key={item.value} value={item.value}>
                                    {item.label}
                                </SelectItem>
                            ))}
                        </SelectContent>
                    </Select>
                </Field>
                <p className="text-sm font-medium whitespace-nowrap">
                    {t.pageOf(pageIndex + 1, Math.max(table.getPageCount(), 1))}
                </p>
                <div className="flex items-center gap-2">
                    <Button
                        variant="outline"
                        size="icon-sm"
                        className="hidden lg:inline-flex"
                        onClick={() => table.firstPage()}
                        disabled={!table.getCanPreviousPage()}
                        aria-label={t.first}
                    >
                        <ChevronsLeftIcon />
                    </Button>
                    <Button
                        variant="outline"
                        size="icon-sm"
                        onClick={() => table.previousPage()}
                        disabled={!table.getCanPreviousPage()}
                        aria-label={t.previous}
                    >
                        <ChevronLeftIcon />
                    </Button>
                    <Button
                        variant="outline"
                        size="icon-sm"
                        onClick={() => table.nextPage()}
                        disabled={!table.getCanNextPage()}
                        aria-label={t.next}
                    >
                        <ChevronRightIcon />
                    </Button>
                    <Button
                        variant="outline"
                        size="icon-sm"
                        className="hidden lg:inline-flex"
                        onClick={() => table.lastPage()}
                        disabled={!table.getCanNextPage()}
                        aria-label={t.last}
                    >
                        <ChevronsRightIcon />
                    </Button>
                </div>
            </div>
        </div>
    );
}
