// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { usePage } from '@inertiajs/react';

import en from './en';
import nl, { type Messages } from './nl';

/** Names a language of the interface, as the server shares it in the `locale` prop. */
export type Locale = 'nl' | 'en';

const messages: Record<Locale, Messages> = { nl, en };

/** Lists every language of the interface, each named in itself ("Nederlands", "English"). */
export const locales = Object.entries(messages).flatMap(([code, language]) =>
    isLocale(code) ? [{ code, name: language.language.name }] : [],
);

/** Tells whether a value names a language of the interface. */
export function isLocale(value: string): value is Locale {
    return value in messages;
}

/** Returns the messages in the language of the current page. */
export function useMessages(): Messages {
    return messages[usePage().props.locale];
}

/**
 * Returns a server validation message, which arrives as a key of `validation`, in the page's
 * language. A key may carry one argument after a `|`, such as `bankUnknownAccount|…0001`.
 */
export function validationMessage(t: Messages, key: string): string {
    const at = key.indexOf('|');
    const [name, argument] = at < 0 ? [key, ''] : [key.slice(0, at), key.slice(at + 1)];
    const byKey: Partial<Record<string, string | ((argument: string) => string)>> = t.validation;
    const message = byKey[name];
    return typeof message === 'function' ? message(argument) : (message ?? key);
}

/**
 * Returns formatters for amounts in whole cents and ISO dates in the page's language. A sign stands
 * before the euro sign in every language ("-€ 912,40"), as Dutch bookkeeping writes it.
 */
export function useFormat() {
    const { locale } = usePage().props;
    const euros = new Intl.NumberFormat(locale, { style: 'currency', currency: 'EUR' });
    const sign = (cents: number, plus: boolean) => (cents < 0 ? '-' : plus && cents > 0 ? '+' : '');
    const format = (cents: number, plus: boolean) => sign(cents, plus) + euros.format(Math.abs(cents) / 100);
    const day = new Intl.DateTimeFormat(locale, { dateStyle: 'medium', timeZone: 'UTC' });
    const moment = new Intl.DateTimeFormat(locale, {
        dateStyle: 'medium',
        timeStyle: 'short',
        timeZone: 'Europe/Amsterdam',
    });
    return {
        money: (cents: number) => format(cents, false),
        signed: (cents: number) => format(cents, true),
        date: (iso: string) => day.format(new Date(iso)),
        dateTime: (iso: string) => moment.format(new Date(iso)),
    };
}

/**
 * Returns OpenCash's label of an ISO 20022 bank transaction family code, or the code itself for a
 * code the external code set does not list.
 */
export function bankTransactionFamilyLabel(t: Messages, code: string): string {
    const byCode: Partial<Record<string, string>> = t.bankTransactionFamily;
    return byCode[code] ?? code;
}
