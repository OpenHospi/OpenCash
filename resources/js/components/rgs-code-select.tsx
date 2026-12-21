// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { usePage } from '@inertiajs/react';
import { useMemo, useState } from 'react';

import {
    Combobox,
    ComboboxCollection,
    ComboboxContent,
    ComboboxEmpty,
    ComboboxGroup,
    ComboboxInput,
    ComboboxItem,
    ComboboxLabel,
    ComboboxList,
} from '@/components/ui/combobox';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { useMessages } from '@/lang';

/** An RGS code with its Omschrijving, which the RGS workbook has in Dutch only. */
export interface RgsCode {
    code: string;
    description: string;
}

/** A heading of the RGS release with the bookable codes under it; an empty description shows no heading. */
export interface RgsGroup {
    code: string;
    description: string;
    codes: RgsCode[];
}

type Listed = RgsCode & { heading: string };

interface Props {
    id: string;
    name: string;
    label: string;
    groups: RgsGroup[];
    defaultValue?: string | null;
    labelClassName?: string;
    onValue?: (code: string) => void;
    /** The message of a refused code, shown under the field. */
    error?: string;
}

/**
 * Finds a bookable RGS code by words of its description or by the code as the user types, under
 * its heading, and submits the code under `name`. Shows at most 50 matches of the thousands.
 */
export function RgsCodeSelect({ id, name, label, groups, defaultValue, labelClassName, onValue, error }: Props) {
    const t = useMessages();
    const { locale } = usePage().props;
    // Each code carries its heading, so a word of the heading finds it too.
    const items = useMemo(
        () =>
            groups.map((group) => ({
                ...group,
                items: group.codes.map((code) => ({ ...code, heading: group.description })),
            })),
        [groups],
    );
    const [value, setValue] = useState(
        () => items.flatMap((group) => group.items).find((code) => code.code === defaultValue) ?? null,
    );

    return (
        <Field data-invalid={error ? true : undefined}>
            <FieldLabel htmlFor={id} className={labelClassName}>
                {label}
            </FieldLabel>
            <Combobox
                items={items}
                name={name}
                locale={locale}
                required
                modal
                limit={50}
                value={value}
                onValueChange={(code: Listed | null) => {
                    setValue(code);
                    onValue?.(code?.code ?? '');
                }}
                itemToStringLabel={(code: Listed) => `${code.description} (${code.code})`}
                itemToStringValue={(code: Listed) => code.code}
                isItemEqualToValue={(code: Listed, value: Listed) => code.code === value.code}
                filter={(code: Listed, query) => {
                    const text = `${code.code} ${code.description} ${code.heading}`.toLocaleLowerCase(locale);
                    return query
                        .toLocaleLowerCase(locale)
                        .split(/\s+/)
                        .every((word) => text.includes(word));
                }}
            >
                <ComboboxInput
                    id={id}
                    aria-label={label}
                    placeholder={t.rekeningschema.searchCode}
                    className="w-full"
                    aria-invalid={error ? true : undefined}
                />
                <ComboboxContent>
                    <ComboboxEmpty>{t.numbered.empty}</ComboboxEmpty>
                    <ComboboxList className="max-h-[min(24rem,calc(var(--available-height)---spacing(9)))]">
                        {(group: RgsGroup & { items: Listed[] }) => (
                            <ComboboxGroup key={group.code} items={group.items}>
                                {group.description && (
                                    <ComboboxLabel className="sticky top-0 z-10 bg-popover font-medium">
                                        {group.description}
                                    </ComboboxLabel>
                                )}
                                <ComboboxCollection>
                                    {(code: Listed) => (
                                        <ComboboxItem key={code.code} value={code} className="items-baseline">
                                            <span className="min-w-0 flex-1 wrap-break-word">{code.description}</span>{' '}
                                            <span className="shrink-0 font-mono text-xs text-muted-foreground">
                                                {code.code}
                                            </span>
                                        </ComboboxItem>
                                    )}
                                </ComboboxCollection>
                            </ComboboxGroup>
                        )}
                    </ComboboxList>
                </ComboboxContent>
            </Combobox>
            <FieldError>{error}</FieldError>
        </Field>
    );
}
