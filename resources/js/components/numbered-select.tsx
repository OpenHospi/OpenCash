// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { usePage } from '@inertiajs/react';
import { useState } from 'react';

import {
    Combobox,
    ComboboxContent,
    ComboboxEmpty,
    ComboboxInput,
    ComboboxItem,
    ComboboxList,
} from '@/components/ui/combobox';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { useMessages } from '@/lang';

/** A kostenplaats or subkostenplaats as the server sends it for a select: only the active ones. */
export interface Numbered {
    value: string;
    number: string;
    name: string;
}

interface Props {
    id: string;
    name: string;
    label: string;
    items: Numbered[];
    defaultValue?: string | null;
    /** Starts empty and may stay empty, with a clear button; otherwise a choice is required. */
    optional?: boolean;
    labelClassName?: string;
    labelledBy?: string;
    onValue?: (value: string) => void;
    /** An item at the end of the list that runs `onSelect` instead of being chosen, such as "Nieuwe subkostenplaats…". */
    action?: { label: string; onSelect: () => void };
    /** Shows at most this many matches, for a list of thousands such as the RGS codes. */
    limit?: number;
    placeholder?: string;
    /** The message of a refused value, shown under the field. */
    error?: string;
}

const ACTION = '';

/**
 * Finds a kostenplaats or subkostenplaats by number or name as the user types, laid out like an
 * account ("210 Borrel"), and submits its value under `name`. Modal for the reason AccountSearch
 * gives.
 */
export function NumberedSelect({
    id,
    name,
    label,
    items,
    defaultValue,
    optional = false,
    labelClassName,
    labelledBy,
    onValue,
    action,
    limit,
    placeholder,
    error,
}: Props) {
    const t = useMessages();
    const { locale } = usePage().props;
    const text = (item: Numbered) => (item.number ? `${item.number} ${item.name}` : item.name);
    const [value, setValue] = useState(items.find((item) => item.value === defaultValue) ?? null);
    const listed = action ? [...items, { value: ACTION, number: '', name: action.label }] : items;
    const numberWidth = { width: `${Math.max(...items.map((item) => item.number.length), 0)}ch` };

    return (
        <Field data-invalid={error ? true : undefined}>
            <FieldLabel htmlFor={id} className={labelClassName}>
                {label}
            </FieldLabel>
            <Combobox
                items={listed}
                name={name}
                locale={locale}
                required={!optional}
                modal
                limit={limit}
                value={value}
                onValueChange={(item: Numbered | null) => {
                    if (action && item?.value === ACTION) {
                        action.onSelect();
                        return;
                    }
                    setValue(item);
                    onValue?.(item?.value ?? '');
                }}
                itemToStringLabel={text}
                itemToStringValue={(item: Numbered) => item.value}
                isItemEqualToValue={(item: Numbered, value: Numbered) => item.value === value.value}
                filter={(item: Numbered, query) => {
                    if (item.value === ACTION) return true;
                    const search = query.trim().toLocaleLowerCase(locale);
                    return item.number.startsWith(search) || text(item).toLocaleLowerCase(locale).includes(search);
                }}
            >
                <ComboboxInput
                    id={id}
                    aria-label={labelledBy ? undefined : label}
                    aria-labelledby={labelledBy}
                    placeholder={placeholder ?? t.numbered.placeholder}
                    className="w-full"
                    showClear={optional}
                    aria-invalid={error ? true : undefined}
                />
                <ComboboxContent>
                    <ComboboxEmpty>{t.numbered.empty}</ComboboxEmpty>
                    <ComboboxList>
                        {(item: Numbered) => (
                            <ComboboxItem key={item.value} value={item} title={item.name}>
                                {item.number && (
                                    <span className="shrink-0 text-muted-foreground tabular-nums" style={numberWidth}>
                                        {item.number}
                                    </span>
                                )}{' '}
                                <span className="truncate">{item.name}</span>
                            </ComboboxItem>
                        )}
                    </ComboboxList>
                </ComboboxContent>
            </Combobox>
            <FieldError>{error}</FieldError>
        </Field>
    );
}
