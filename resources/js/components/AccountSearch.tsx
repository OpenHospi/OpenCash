// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { Combobox } from '@base-ui/react/combobox';
import { Field } from '@base-ui/react/field';
import { usePage } from '@inertiajs/react';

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
}

/** Finds an account by number or name as the user types, and submits its id under `name`. */
export function AccountSearch({ name, label, accounts }: Props) {
    const t = useMessages();
    const { locale } = usePage().props;

    return (
        <Field.Root name={name} className="flex flex-col gap-1">
            <Field.Label className="font-semibold">{label}</Field.Label>
            <Combobox.Root items={accounts} locale={locale} required modal>
                <div className="flex gap-1">
                    <Combobox.Input className="input" />
                    <Combobox.Trigger aria-label={t.account.show} className="btn-quiet px-3">
                        <svg aria-hidden="true" viewBox="0 0 16 16" className="size-4">
                            <path d="M3 6l5 5 5-5" fill="none" stroke="currentColor" strokeWidth="2" />
                        </svg>
                    </Combobox.Trigger>
                </div>
                <Combobox.Portal>
                    <Combobox.Positioner sideOffset={4} className="z-10">
                        <Combobox.Popup className="max-h-72 w-(--anchor-width) overflow-y-auto rounded-md border bg-surface p-1 shadow-lg">
                            <Combobox.Empty className="p-2 empty:hidden">{t.account.empty}</Combobox.Empty>
                            <Combobox.List>
                                {(account: Account) => (
                                    <Combobox.Item
                                        key={account.value}
                                        value={account}
                                        className="cursor-pointer rounded-sm px-2 py-1.5 data-highlighted:bg-primary data-highlighted:text-on-primary"
                                    >
                                        {account.label}
                                    </Combobox.Item>
                                )}
                            </Combobox.List>
                        </Combobox.Popup>
                    </Combobox.Positioner>
                </Combobox.Portal>
            </Combobox.Root>
            <Field.Error className="font-semibold" />
        </Field.Root>
    );
}
