// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { usePage } from '@inertiajs/react';
import { useId } from 'react';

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

/** Names an account as the server sends it: its id, and its number with its name. */
export interface Account {
    value: number;
    label: string;
}

interface Props {
    name: string;
    label: string;
    accounts: Account[];
    /** The server's message for this field, already in the page's language. */
    error?: string;
}

/**
 * Finds an account by number or name as the user types, and submits its id under `name`.
 *
 * Modal, because a non-modal Base UI Combobox hides the page from screen readers while it stays
 * focusable (axe `aria-hidden-focus`); Tab still moves on to the next field. The input carries its
 * label itself as well, since the open list hides the visible one.
 */
export function AccountSearch({ name, label, accounts, error }: Props) {
    const t = useMessages();
    const { locale } = usePage().props;
    const id = useId();

    return (
        <Field data-invalid={error ? true : undefined}>
            <FieldLabel htmlFor={id}>{label}</FieldLabel>
            <Combobox items={accounts} name={name} locale={locale} required modal>
                <ComboboxInput
                    id={id}
                    aria-label={label}
                    aria-invalid={error ? true : undefined}
                    placeholder={t.account.placeholder}
                    showClear
                    className="w-full"
                />
                <ComboboxContent>
                    <ComboboxEmpty>{t.account.empty}</ComboboxEmpty>
                    <ComboboxList>
                        {(account: Account) => (
                            <ComboboxItem key={account.value} value={account}>
                                {account.label}
                            </ComboboxItem>
                        )}
                    </ComboboxList>
                </ComboboxContent>
            </Combobox>
            <FieldError>{error}</FieldError>
        </Field>
    );
}
