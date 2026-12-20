// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { CornerDownRightIcon, PlusIcon, Trash2Icon } from 'lucide-react';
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

/** Where a field sits on a compact line, which keeps three to six columns. */
export type LineSpan = 'half' | 'halfStart' | 'halfEnd' | 'third' | 'thirdStart' | 'thirdMid' | 'thirdEndTop';

const spans: Record<LineSpan, string> = {
    half: '@xs:col-span-3',
    halfStart: '@xs:col-span-3 @xs:col-start-1',
    halfEnd: '@xs:col-span-3 @xs:col-start-4',
    third: '@xs:col-span-2',
    thirdStart: '@xs:col-span-2 @xs:col-start-1',
    thirdMid: '@xs:col-span-2 @xs:col-start-3',
    // The last field of the first row of fields, though it follows the subkostenplaats in a wide row.
    thirdEndTop: '@xs:col-span-2 @xs:col-start-5 @xs:row-start-2',
};

/** One field of a line: a column of the row when the form is wide, a place on the compact line otherwise. */
export function LineCell({ span, children }: { span: LineSpan; children: ReactNode }) {
    return (
        <div
            className={cn('col-span-full min-w-0 @3xl:col-span-1 @3xl:col-start-auto @3xl:row-start-auto', spans[span])}
        >
            {children}
        </div>
    );
}

/** The subkostenplaats of a line, under its kostenplaats with a turn arrow while the line is compact. */
export function SubCell({ span, children }: { span: LineSpan; children: ReactNode }) {
    return (
        <LineCell span={span}>
            <div className="flex items-end gap-1.5 @3xl:block">
                <CornerDownRightIcon aria-hidden className="mb-2.5 size-4 shrink-0 text-muted-foreground @3xl:hidden" />
                <div className="min-w-0 flex-1">{children}</div>
            </div>
        </LineCell>
    );
}

/** The empty subkostenplaats column of a wide line whose kostenplaats has none; a compact line leaves it out. */
export function NoSubCell() {
    return (
        <span aria-hidden className="hidden h-9 leading-9 text-muted-foreground @3xl:block">
            —
        </span>
    );
}

/**
 * Whether the labels of the fields of a line show: on a compact line only on the first one, never under
 * the column headers. Every field is still named by its column and the line.
 */
export const lineLabel = (index: number) => (index === 0 ? '@3xl:sr-only' : 'sr-only');

/**
 * One line: a row under the column headers when the form has the width, otherwise a compact block of
 * two or three fields a row under a header with "Regel 2" and the remove button.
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
                'grid scroll-mb-40 grid-cols-[minmax(0,1fr)_auto] gap-x-3 gap-y-2 border-t pt-3 **:scroll-mb-40 first-of-type:border-t-0 first-of-type:pt-0 @xs:grid-cols-6 @3xl:items-start @3xl:gap-3 @3xl:border-t-0 @3xl:pt-0',
                columns,
            )}
        >
            <legend className="sr-only">{n.line(number)}</legend>
            <span id={`${id}-name`} hidden>
                {n.line(number)}
            </span>
            <span
                aria-hidden
                className="col-start-1 row-start-1 self-center text-sm font-medium text-muted-foreground tabular-nums @xs:col-span-5 @3xl:col-span-1 @3xl:col-start-auto @3xl:row-start-auto @3xl:h-9 @3xl:leading-9"
            >
                <span className="@3xl:hidden">{n.line(number)}</span>
                <span className="hidden @3xl:inline">{number}</span>
            </span>
            {children}
            <div className="col-start-2 row-start-1 flex min-h-8 justify-end @xs:col-start-6 @3xl:col-start-auto @3xl:row-start-auto">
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

/** "Regel toevoegen" and the totals under the lines, kept in view at the bottom while the lines scroll. */
export function LineFooter({ addLine, children }: { addLine: () => void; children: ReactNode }) {
    const n = useMessages().newBooking;
    return (
        // Wide, the padding lines the button and the totals up with the fields between the line
        // number and the remove button.
        <div className="sticky bottom-0 z-10 flex flex-wrap items-start justify-between gap-4 border-t bg-background py-3 @3xl:pr-11 @3xl:pl-9">
            <Button type="button" variant="outline" onClick={addLine}>
                <PlusIcon data-icon="inline-start" />
                {n.addLine}
            </Button>
            <div className="flex flex-col items-end gap-2">{children}</div>
        </div>
    );
}
