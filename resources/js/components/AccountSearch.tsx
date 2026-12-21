// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { usePage } from '@inertiajs/react';
import { useId } from 'react';

import type { AccountKind } from '@/components/account-link';
import { Badge } from '@/components/ui/badge';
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

/** Names an enabled account as the server sends it; `kostenplaats` is set when the account belongs to one. */
export interface Account {
    value: number;
    number: string;
    name: string;
    kostenplaats?: string | null;
    kind?: AccountKind;
    /** Whether a line on the account names a relatie: the debiteuren and crediteuren. */
    openItems?: boolean;
    /** Whether the account holds the cost of fixed assets (RGS BMva or BIva ..Vvp). */
    asset?: boolean;
    /** Whether the account holds small purchases booked as costs at once (RGS WBedEemKai). */
    small?: boolean;
}

interface Props {
    name: string;
    label: string;
    accounts: Account[];
    /** The server's message for this field, already in the page's language. */
    error?: string;
    /** The number of the account the field starts with. */
    defaultNumber?: string;
    /** Classes for the label, such as `sr-only` under a column header that names the field. */
    labelClassName?: string;
    /** The ids of the elements that name the field, such as its column header and its line. */
    labelledBy?: string;
    /** Hears the chosen account, or null when the field is cleared. */
    onAccount?: (account: Account | null) => void;
}

/**
 * Finds an account by number or name as the user types, grouped by rubriek (the number's first
 * digit, docs/ARCHITECTURE.md 4.8), and submits its id under `name`.
 *
 * Modal, because a non-modal Base UI Combobox hides the page from screen readers while it stays
 * focusable (axe `aria-hidden-focus`); Tab still moves on to the next field. The input carries its
 * label itself as well, since the open list hides the visible one.
 */
export function AccountSearch({
    name,
    label,
    accounts,
    error,
    defaultNumber,
    labelClassName,
    labelledBy,
    onAccount,
}: Props) {
    const t = useMessages();
    const { locale } = usePage().props;
    const id = useId();
    const rubrieken: Partial<Record<string, string>> = t.account.rubrieken;
    const groups = [...Map.groupBy(accounts, (account) => account.number.charAt(0))].map(([rubriek, items]) => ({
        rubriek,
        items,
    }));
    // Every number of a vereniging has one length, so one column width lines them all up.
    const numberWidth = { width: `${accounts[0]?.number.length ?? 4}ch` };
    const text = (account: Account) => `${account.number}  ${account.name}`;

    return (
        <Field data-invalid={error ? true : undefined}>
            <FieldLabel htmlFor={id} className={labelClassName}>
                {label}
            </FieldLabel>
            <Combobox
                items={groups}
                name={name}
                locale={locale}
                required
                modal
                defaultValue={accounts.find((account) => account.number === defaultNumber) ?? null}
                onValueChange={(account: Account | null) => onAccount?.(account)}
                itemToStringLabel={text}
                itemToStringValue={(account: Account) => String(account.value)}
                isItemEqualToValue={(item: Account, value: Account) => item.value === value.value}
                filter={(account: Account, query) => {
                    const search = query.trim().toLocaleLowerCase(locale);
                    return (
                        account.number.startsWith(search) || text(account).toLocaleLowerCase(locale).includes(search)
                    );
                }}
            >
                <ComboboxInput
                    id={id}
                    aria-label={labelledBy ? undefined : label}
                    aria-labelledby={labelledBy}
                    aria-invalid={error ? true : undefined}
                    placeholder={t.account.placeholder}
                    showClear
                    className="w-full"
                />
                <ComboboxContent>
                    <ComboboxEmpty>{t.account.empty}</ComboboxEmpty>
                    <ComboboxList>
                        {(group: { rubriek: string; items: Account[] }) => (
                            <ComboboxGroup key={group.rubriek} items={group.items}>
                                <ComboboxLabel>{rubrieken[group.rubriek]}</ComboboxLabel>
                                <ComboboxCollection>
                                    {(account: Account) => (
                                        <ComboboxItem key={account.value} value={account} title={account.name}>
                                            <span
                                                className="shrink-0 text-muted-foreground tabular-nums"
                                                style={numberWidth}
                                            >
                                                {account.number}
                                            </span>{' '}
                                            <span className="truncate">{account.name}</span>
                                            {account.kostenplaats && (
                                                <Badge variant="outline" className="ml-auto">
                                                    {account.kostenplaats}
                                                </Badge>
                                            )}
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
