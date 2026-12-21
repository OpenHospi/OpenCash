// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { PlusCircleIcon } from 'lucide-react';
import { type FormEvent, type ReactNode, useState } from 'react';

import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { Separator } from '@/components/ui/separator';
import { useMessages } from '@/lang';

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
