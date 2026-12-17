// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { usePage } from '@inertiajs/react';
import { useId, useState } from 'react';

import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { InputGroup, InputGroupAddon, InputGroupInput, InputGroupText } from '@/components/ui/input-group';
import { useMessages } from '@/lang';
import { parseCents } from '@/money';

interface Props {
    /** The field it submits in cents; without it the amount only shows. */
    name?: string;
    label: string;
    /** The server's message for this field, already in the page's language. */
    error?: string;
    /** The amount the field starts with, in cents. */
    defaultCents?: number;
    /** Hears every change of the amount, in cents, or null while the text is no amount. */
    onCents?: (cents: number | null) => void;
    /** Classes for the label, such as `sr-only` under a column header that names the field. */
    labelClassName?: string;
    /** The ids of the elements that name the field, such as its column header and its line. */
    labelledBy?: string;
    required?: boolean;
    /** Takes a minus sign, for a saldo on the other side than usual. */
    signed?: boolean;
}

/**
 * Takes an amount as the user's language writes it and submits it under `name` in whole cents.
 *
 * Base UI Number Field holds a float and submits euros, which misreads Dutch "12.50" as 1250 and
 * rounds "1,005" without a word, so the text is read by {@link parseCents} instead.
 */
export function AmountInput({
    name,
    label,
    error,
    defaultCents,
    onCents,
    labelClassName,
    labelledBy,
    required = true,
    signed = false,
}: Props) {
    const t = useMessages();
    const { locale } = usePage().props;
    const id = useId();
    const [text, setText] = useState(() =>
        defaultCents === undefined
            ? ''
            : new Intl.NumberFormat(locale, { minimumFractionDigits: 2 }).format(defaultCents / 100),
    );
    const [left, setLeft] = useState(false);
    const cents = parseCents(text, locale, signed);
    const message = left && text !== '' && cents === null ? t.amount.invalid : error;

    return (
        <Field data-invalid={message ? true : undefined}>
            <FieldLabel htmlFor={id} className={labelClassName}>
                {label}
            </FieldLabel>
            <InputGroup>
                <InputGroupAddon>
                    <InputGroupText aria-hidden>€</InputGroupText>
                </InputGroupAddon>
                <InputGroupInput
                    id={id}
                    inputMode="decimal"
                    autoComplete="off"
                    required={required}
                    value={text}
                    onChange={(event) => {
                        setText(event.target.value);
                        onCents?.(parseCents(event.target.value, locale, signed));
                    }}
                    onBlur={() => {
                        setLeft(true);
                        if (cents !== null) {
                            const euros = new Intl.NumberFormat(locale, { minimumFractionDigits: 2 });
                            setText(euros.format(cents / 100));
                        }
                    }}
                    aria-labelledby={labelledBy}
                    aria-invalid={message ? true : undefined}
                    aria-describedby={message ? `${id}-error` : undefined}
                    className="text-right tabular-nums"
                />
            </InputGroup>
            {name && <input type="hidden" name={name} value={cents ?? ''} />}
            <FieldError id={`${id}-error`}>{message}</FieldError>
        </Field>
    );
}
