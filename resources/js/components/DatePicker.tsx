// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { usePage } from '@inertiajs/react';
import { format } from 'date-fns';
import { enGB, nl } from 'date-fns/locale';
import { CalendarIcon } from 'lucide-react';
import { useId, useState } from 'react';

import { Button } from '@/components/ui/button';
import { Calendar } from '@/components/ui/calendar';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { useMessages } from '@/lang';

interface Props {
    name: string;
    label: string;
    /** The server's message for this field, already in the page's language. */
    error?: string;
    /** The date the field starts with, as an ISO date. */
    defaultValue?: string;
    /** Called with the chosen day as an ISO date. */
    onValue?: (value: string) => void;
}

const calendarLocales = { nl, en: enGB };

// shadcn/ui's Date Picker (Popover with Calendar) in the user's language; the form receives the
// date as an ISO date (yyyy-mm-dd), without a time or a time zone.
export function DatePicker({ name, label, error, defaultValue, onValue }: Props) {
    const t = useMessages();
    const { locale } = usePage().props;
    const id = useId();
    const [open, setOpen] = useState(false);
    const [date, setDate] = useState<Date | undefined>(() =>
        defaultValue ? new Date(`${defaultValue}T00:00:00`) : undefined,
    );

    return (
        <Field data-invalid={error ? true : undefined}>
            <FieldLabel htmlFor={id}>{label}</FieldLabel>
            <Popover open={open} onOpenChange={setOpen}>
                <PopoverTrigger
                    render={
                        <Button
                            id={id}
                            variant="outline"
                            data-empty={!date}
                            aria-invalid={error ? true : undefined}
                            aria-describedby={error ? `${id}-error` : undefined}
                            className="justify-start border-input bg-transparent text-left font-normal data-[empty=true]:text-muted-foreground dark:bg-input/30"
                        />
                    }
                >
                    <CalendarIcon />
                    {date ? new Intl.DateTimeFormat(locale, { dateStyle: 'long' }).format(date) : t.date.pick}
                </PopoverTrigger>
                <PopoverContent className="w-auto p-0" align="start">
                    <Calendar
                        mode="single"
                        locale={calendarLocales[locale]}
                        selected={date}
                        defaultMonth={date}
                        onSelect={(day) => {
                            setDate(day);
                            setOpen(false);
                            if (day) onValue?.(format(day, 'yyyy-MM-dd'));
                        }}
                    />
                </PopoverContent>
            </Popover>
            <input type="hidden" name={name} value={date ? format(date, 'yyyy-MM-dd') : ''} />
            <FieldError id={`${id}-error`}>{error}</FieldError>
        </Field>
    );
}
