// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { PlusCircleIcon } from 'lucide-react';
import { type FormEvent, type ReactNode, useState } from 'react';

import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Field, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { Separator } from '@/components/ui/separator';
import { useFormat, useMessages } from '@/lang';

interface Props {
    title: string;
    /** What the filter holds now, as the badge shows it, or null when it is off. */
    value: string | null;
    /** The fields; they apply when the form submits. */
    children: ReactNode;
    onApply: () => void;
    onClear: () => void;
}

/**
 * A filter of a data table that takes typed values, such as a date range or an amount: a dashed
 * button as the faceted filters have, with the fields in its popover.
 */
export function DataTablePopoverFilter({ title, value, children, onApply, onClear }: Props) {
    const t = useMessages().table;
    const [open, setOpen] = useState(false);
    const apply = (event: FormEvent) => {
        event.preventDefault();
        setOpen(false);
        onApply();
    };

    return (
        <Popover open={open} onOpenChange={setOpen}>
            <PopoverTrigger render={<Button variant="outline" size="sm" className="border-dashed" />}>
                <PlusCircleIcon data-icon="inline-start" />
                {title}
                {value && (
                    <>
                        <Separator orientation="vertical" className="mx-1 h-4" />
                        <Badge variant="secondary" className="rounded-sm px-1 font-normal">
                            {value}
                        </Badge>
                    </>
                )}
            </PopoverTrigger>
            <PopoverContent className="w-72" align="start">
                <form onSubmit={apply} className="flex flex-col gap-3">
                    {children}
                    <div className="flex justify-end gap-2">
                        {value && (
                            <Button
                                type="button"
                                variant="ghost"
                                size="sm"
                                onClick={() => {
                                    setOpen(false);
                                    onClear();
                                }}
                            >
                                {t.clear}
                            </Button>
                        )}
                        <Button type="submit" size="sm">
                            {t.apply}
                        </Button>
                    </div>
                </form>
            </PopoverContent>
        </Popover>
    );
}

/** A date range: the first and the last day it keeps, each optional. */
export interface DateRange {
    van: string | null;
    tot: string | null;
}

/** A filter of a data table on a date range, with both days in its popover. */
export function DataTableDateFilter({
    title,
    range,
    onChange,
}: {
    title: string;
    range: DateRange;
    onChange: (range: DateRange) => void;
}) {
    const t = useMessages();
    const { date } = useFormat();
    const [van, setVan] = useState(range.van ?? '');
    const [tot, setTot] = useState(range.tot ?? '');
    const value =
        range.van || range.tot
            ? [range.van && date(range.van), range.tot && date(range.tot)].map((day) => day || '…').join(' – ')
            : null;

    return (
        <DataTablePopoverFilter
            title={title}
            value={value}
            onApply={() => onChange({ van: van || null, tot: tot || null })}
            onClear={() => onChange({ van: null, tot: null })}
        >
            <Field>
                <FieldLabel htmlFor="van">{t.table.from}</FieldLabel>
                <Input id="van" type="date" value={van} onChange={(event) => setVan(event.target.value)} />
            </Field>
            <Field>
                <FieldLabel htmlFor="tot">{t.table.to}</FieldLabel>
                <Input id="tot" type="date" value={tot} onChange={(event) => setTot(event.target.value)} />
            </Field>
        </DataTablePopoverFilter>
    );
}
