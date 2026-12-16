// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { Field } from '@base-ui/react/field';
import { usePage } from '@inertiajs/react';
import { useState } from 'react';

import { useMessages } from '@/lang';
import { parseCents } from '@/money';

interface Props {
    name: string;
    label: string;
}

/**
 * Takes an amount as the user's language writes it and submits it under `name` in whole cents.
 *
 * Base UI Number Field holds a float and submits euros, which misreads Dutch "12.50" as 1250 and
 * rounds "1,005" without a word, so the text is read by {@link parseCents} instead.
 */
export function AmountInput({ name, label }: Props) {
    const t = useMessages();
    const { locale } = usePage().props;
    const [cents, setCents] = useState<number | null>(null);

    return (
        <Field.Root
            name={name}
            validationMode="onBlur"
            validate={(value) => (parseCents(String(value), locale) === null ? t.amount.invalid : null)}
            className="flex flex-col gap-1"
        >
            <Field.Label className="font-semibold">{label}</Field.Label>
            <Field.Control
                inputMode="decimal"
                autoComplete="off"
                required
                className="input num"
                onValueChange={(value) => setCents(parseCents(value, locale))}
                render={(props) => <input {...props} name={undefined} />}
            />
            <input type="hidden" name={name} value={cents ?? ''} />
            <Field.Error className="font-semibold" />
        </Field.Root>
    );
}
