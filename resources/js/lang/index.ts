// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { usePage } from '@inertiajs/react';

import { euros, wholeEuros } from '@/lib/money';

import type { Messages } from './nl';

/** Names a language of the interface, as the server shares it in the `locale` prop. */
export type Locale = 'nl' | 'en';

// Each language is its own chunk, so a visitor downloads only the messages of the page's language.
const load: Record<Locale, () => Promise<{ default: Messages }>> = {
    nl: () => import('./nl'),
    en: () => import('./en'),
};
const messages: Partial<Record<Locale, Messages>> = {};

/** Lists every language of the interface, each named in itself, as its `language.name` does. */
export const locales: { code: Locale; name: string }[] = [
    { code: 'nl', name: 'Nederlands' },
    { code: 'en', name: 'English' },
];

/** Tells whether a value names a language of the interface. */
export function isLocale(value: string): value is Locale {
    return value in load;
}

/** Loads the messages of a language, before a page in it renders. */
export async function loadMessages(locale: Locale): Promise<void> {
    messages[locale] ??= (await load[locale]()).default;
}

/** Returns the messages in the language of the current page. */
export function useMessages(): Messages {
    const { locale } = usePage().props;
    const loaded = messages[locale];
    if (!loaded) {
        throw new Error(`The messages of ${locale} are not loaded`);
    }
    return loaded;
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

/** Returns formatters for amounts in whole cents and ISO dates in the page's language. */
export function useFormat() {
    const { locale } = usePage().props;
    const day = new Intl.DateTimeFormat(locale, { dateStyle: 'medium', timeZone: 'UTC' });
    const moment = new Intl.DateTimeFormat(locale, {
        dateStyle: 'medium',
        timeStyle: 'short',
        timeZone: 'Europe/Amsterdam',
    });
    return {
        money: (cents: number) => euros(locale, cents),
        signed: (cents: number) => euros(locale, cents, true),
        /** Cents the server rounded to whole euros, shown without cents. */
        whole: (cents: number) => wholeEuros(locale, cents),
        /** An exact decimal amount in another currency, as its ISO 4217 code shows it. */
        currency: (amount: string, currency: string) =>
            new Intl.NumberFormat(locale, { style: 'currency', currency, maximumFractionDigits: 20 }).format(
                amount as Intl.StringNumericLiteral,
            ),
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
