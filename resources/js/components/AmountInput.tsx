// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { usePage } from '@inertiajs/react';
import { useId, useState } from 'react';

import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { useMessages } from '@/lang';
import { parseCents } from '@/money';

interface Props {
    name: string;
    label: string;
    /** The server's message for this field, already in the page's language. */
    error?: string;
}

/**
 * Takes an amount as the user's language writes it and submits it under `name` in whole cents.
 *
 * Base UI Number Field holds a float and submits euros, which misreads Dutch "12.50" as 1250 and
 * rounds "1,005" without a word, so the text is read by {@link parseCents} instead.
 */
export function AmountInput({ name, label, error }: Props) {
    const t = useMessages();
    const { locale } = usePage().props;
    const id = useId();
    const [text, setText] = useState('');
    const [left, setLeft] = useState(false);
    const cents = parseCents(text, locale);
    const message = left && text !== '' && cents === null ? t.amount.invalid : error;

    return (
        <Field data-invalid={message ? true : undefined}>
            <FieldLabel htmlFor={id}>{label}</FieldLabel>
            <Input
                id={id}
                inputMode="decimal"
                autoComplete="off"
                required
                value={text}
                onChange={(event) => setText(event.target.value)}
                onBlur={() => {
                    setLeft(true);
                    if (cents !== null) {
                        const euros = new Intl.NumberFormat(locale, { minimumFractionDigits: 2 });
                        setText(euros.format(cents / 100));
                    }
                }}
                aria-invalid={message ? true : undefined}
                aria-describedby={message ? `${id}-error` : undefined}
                className="text-right tabular-nums"
            />
            <input type="hidden" name={name} value={cents ?? ''} />
            <FieldError id={`${id}-error`}>{message}</FieldError>
        </Field>
    );
}
