// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { usePage } from '@inertiajs/react';
import { type ReactNode, useId, useState } from 'react';

import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { InputGroup, InputGroupAddon, InputGroupInput, InputGroupText } from '@/components/ui/input-group';
import { useMessages } from '@/lang';
import { formatCents, parseCents, typedAmount } from '@/money';

interface Props {
    /** The field it submits in cents; without it the amount only shows. */
    name?: string;
    label: ReactNode;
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
    /** An example shown while the field is empty; never a value. */
    placeholder?: string;
}

/**
 * Takes an amount as the user's language writes it and submits it under `name` in whole cents.
 *
 * Typing stops at two decimals, a paste is rounded to cents at once and every readable amount is
 * rewritten in the locale's format on blur, so the user sees what is booked (#1041). Base UI Number
 * Field holds a float and submits euros, so the text is read by {@link parseCents} instead.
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
    placeholder,
}: Props) {
    const t = useMessages();
    const { locale } = usePage().props;
    const id = useId();
    const [text, setText] = useState(() => (defaultCents === undefined ? '' : formatCents(defaultCents, locale)));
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
                    placeholder={placeholder}
                    value={text}
                    onChange={(event) => {
                        const typed = event.target.value;
                        if (!typedAmount(typed, locale, signed)) {
                            return;
                        }
                        setText(typed);
                        onCents?.(parseCents(typed, locale, signed));
                    }}
                    onPaste={(event) => {
                        const field = event.currentTarget;
                        const pasted = event.clipboardData.getData('text');
                        const next =
                            field.value.slice(0, field.selectionStart ?? field.value.length) +
                            pasted +
                            field.value.slice(field.selectionEnd ?? field.value.length);
                        const read = parseCents(next, locale, signed);
                        if (read !== null || !typedAmount(next, locale, signed)) {
                            event.preventDefault();
                        }
                        if (read !== null) {
                            setText(formatCents(read, locale));
                            onCents?.(read);
                        }
                    }}
                    onBlur={() => {
                        setLeft(true);
                        if (cents !== null) {
                            setText(formatCents(cents, locale));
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
