// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { usePage } from '@inertiajs/react';

import {
    Combobox,
    ComboboxContent,
    ComboboxEmpty,
    ComboboxInput,
    ComboboxItem,
    ComboboxList,
} from '@/components/ui/combobox';
import { Field, FieldLabel } from '@/components/ui/field';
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
    /** The text of the empty choice; without it a choice is required. */
    none?: string;
    labelClassName?: string;
    labelledBy?: string;
    onValue?: (value: string) => void;
}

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
    none,
    labelClassName,
    labelledBy,
    onValue,
}: Props) {
    const t = useMessages();
    const { locale } = usePage().props;
    const choices = none === undefined ? items : [{ value: '', number: '', name: none }, ...items];
    const text = (item: Numbered) => (item.number ? `${item.number} ${item.name}` : item.name);
    const numberWidth = { width: `${Math.max(...items.map((item) => item.number.length), 0)}ch` };

    return (
        <Field>
            <FieldLabel htmlFor={id} className={labelClassName}>
                {label}
            </FieldLabel>
            <Combobox
                items={choices}
                name={name}
                locale={locale}
                required={none === undefined}
                modal
                defaultValue={choices.find((item) => item.value === (defaultValue ?? '')) ?? null}
                onValueChange={(item: Numbered | null) => onValue?.(item?.value ?? '')}
                itemToStringLabel={text}
                itemToStringValue={(item: Numbered) => item.value}
                isItemEqualToValue={(item: Numbered, value: Numbered) => item.value === value.value}
                filter={(item: Numbered, query) => {
                    const search = query.trim().toLocaleLowerCase(locale);
                    return item.number.startsWith(search) || text(item).toLocaleLowerCase(locale).includes(search);
                }}
            >
                <ComboboxInput
                    id={id}
                    aria-label={labelledBy ? undefined : label}
                    aria-labelledby={labelledBy}
                    placeholder={t.numbered.placeholder}
                    className="w-full"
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
        </Field>
    );
}
