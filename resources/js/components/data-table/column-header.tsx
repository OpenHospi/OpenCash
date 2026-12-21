// SPDX-FileCopyrightText: shadcn
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import type { Column, RowData } from '@tanstack/react-table';
import { ArrowDownIcon, ArrowUpIcon, ChevronsUpDownIcon } from 'lucide-react';
import { cn } from 'cn';

import type { features } from '@/components/data-table/data-table';
import { Button } from '@/components/ui/button';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuItem,
    DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { useMessages } from '@/lang';

interface Props<TData extends RowData> {
    column: Column<typeof features, TData>;
    title: string;
    className?: string;
}

// The column header of shadcn/ui's Tasks example, without hiding columns.
/** The title of a column, with a menu that sorts it up or down when the column sorts. */
export function DataTableColumnHeader<TData extends RowData>({ column, title, className }: Props<TData>) {
    const t = useMessages().table;
    if (!column.getCanSort()) {
        return <span className={className}>{title}</span>;
    }
    const sorted = column.getIsSorted();

    return (
        <div className={cn('flex items-center', className)}>
            <DropdownMenu>
                <DropdownMenuTrigger
                    render={<Button variant="ghost" size="sm" className="-ml-2.5 h-8 data-popup-open:bg-muted" />}
                    aria-label={t.sortBy(title)}
                >
                    <span>{title}</span>
                    {sorted === 'desc' ? (
                        <ArrowDownIcon data-icon="inline-end" />
                    ) : sorted === 'asc' ? (
                        <ArrowUpIcon data-icon="inline-end" />
                    ) : (
                        <ChevronsUpDownIcon data-icon="inline-end" className="text-muted-foreground" />
                    )}
                </DropdownMenuTrigger>
                <DropdownMenuContent align="start">
                    <DropdownMenuItem onClick={() => column.toggleSorting(false)}>
                        <ArrowUpIcon />
                        {t.sortAsc}
                    </DropdownMenuItem>
                    <DropdownMenuItem onClick={() => column.toggleSorting(true)}>
                        <ArrowDownIcon />
                        {t.sortDesc}
                    </DropdownMenuItem>
                </DropdownMenuContent>
            </DropdownMenu>
        </div>
    );
}
