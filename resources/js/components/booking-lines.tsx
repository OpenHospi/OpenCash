// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { PlusIcon, Trash2Icon } from 'lucide-react';
import type { ReactNode } from 'react';

import { Button } from '@/components/ui/button';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { useMessages } from '@/lang';
import { cn } from 'cn';

/** A plain select under its label, such as the kas or bank account of a booking. */
export function SimpleSelect({
    id,
    label,
    items,
    defaultValue,
    name,
    onValue,
    labelClassName,
    labelledBy,
    error,
}: {
    id: string;
    label: string;
    items: { value: string; label: string }[];
    defaultValue?: string;
    /** The form field it submits; without it the caller submits the value itself. */
    name?: string;
    onValue?: (value: string) => void;
    labelClassName?: string;
    labelledBy?: string;
    /** The server's message for this field, already in the page's language. */
    error?: string;
}) {
    return (
        <Field data-invalid={error ? true : undefined}>
            <FieldLabel htmlFor={id} className={labelClassName}>
                {label}
            </FieldLabel>
            <Select
                name={name}
                defaultValue={defaultValue ?? items[0]?.value}
                items={items}
                onValueChange={(value: string | null) => value !== null && onValue?.(value)}
            >
                <SelectTrigger
                    id={id}
                    aria-labelledby={labelledBy}
                    aria-invalid={error ? true : undefined}
                    className="w-full"
                >
                    <SelectValue />
                </SelectTrigger>
                <SelectContent>
                    {items.map((item) => (
                        <SelectItem key={item.value} value={item.value}>
                            {item.label}
                        </SelectItem>
                    ))}
                </SelectContent>
            </Select>
            <FieldError>{error}</FieldError>
        </Field>
    );
}

/** The column headers of the lines, shown once above them when the form has the width for rows. */
export function LineHeader({
    id,
    columns,
    headers,
}: {
    id: string;
    columns: string;
    headers: { key: string; label: string; end?: boolean }[];
}) {
    return (
        <div aria-hidden className={cn('hidden gap-3 text-sm font-medium @3xl:grid', columns)}>
            <span />
            {headers.map((header) => (
                <span key={header.key} id={`${id}-${header.key}`} className={cn(header.end && 'text-right')}>
                    {header.label}
                </span>
            ))}
        </div>
    );
}

/**
 * One line: a row under the column headers when the form has the width, otherwise a stack of
 * labelled fields under a header with "Regel 2" and the remove button. Each field is named by its
 * column and the line.
 */
export function LineRow({
    id,
    number,
    columns,
    onRemove,
    children,
}: {
    id: string;
    number: number;
    columns: string;
    onRemove?: () => void;
    children: ReactNode;
}) {
    const n = useMessages().newBooking;
    return (
        <fieldset
            id={id}
            className={cn(
                'grid grid-cols-[minmax(0,1fr)_auto] gap-3 border-t pt-4 *:data-[slot=field]:col-span-full first-of-type:border-t-0 first-of-type:pt-0 @3xl:items-start @3xl:border-t-0 @3xl:pt-0 @3xl:*:data-[slot=field]:col-span-1',
                columns,
            )}
        >
            <legend className="sr-only">{n.line(number)}</legend>
            <span id={`${id}-name`} hidden>
                {n.line(number)}
            </span>
            <span
                aria-hidden
                className="row-start-1 self-center text-sm font-medium text-muted-foreground tabular-nums @3xl:row-start-auto @3xl:h-9 @3xl:leading-9"
            >
                <span className="@3xl:hidden">{n.line(number)}</span>
                <span className="hidden @3xl:inline">{number}</span>
            </span>
            {children}
            <div className="col-start-2 row-start-1 @3xl:col-start-auto @3xl:row-start-auto">
                {onRemove && (
                    <Button
                        type="button"
                        variant="destructive"
                        size="icon-sm"
                        aria-label={n.removeLine(number)}
                        onClick={onRemove}
                    >
                        <Trash2Icon />
                    </Button>
                )}
            </div>
        </fieldset>
    );
}

/** "Regel toevoegen" under the lines, and the totals under the amount column. */
export function LineFooter({
    columns,
    addLine,
    children,
}: {
    columns: string;
    addLine: () => void;
    children: ReactNode;
}) {
    const n = useMessages().newBooking;
    return (
        <div className={cn('grid grid-cols-1 gap-4 border-t pt-4', columns)}>
            <div className="@3xl:col-start-2 @3xl:col-end-[-2]">
                <Button type="button" variant="outline" onClick={addLine}>
                    <PlusIcon data-icon="inline-start" />
                    {n.addLine}
                </Button>
            </div>
            <div className="flex flex-col items-end gap-2 @3xl:col-start-2 @3xl:col-end-[-2]">{children}</div>
        </div>
    );
}
