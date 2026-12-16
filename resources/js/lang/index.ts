// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { usePage } from '@inertiajs/react';

import en from './en';
import nl, { type Messages } from './nl';

/** Names a language of the interface, as the server shares it in the `locale` prop. */
export type Locale = 'nl' | 'en';

const messages: Record<Locale, Messages> = { nl, en };

/** Returns the messages in the language of the current page. */
export function useMessages(): Messages {
    return messages[usePage().props.locale];
}

/** Returns a server validation message, which arrives as a key of `validation`, in the page's language. */
export function validationMessage(t: Messages, key: string): string {
    const byKey: Partial<Record<string, string>> = t.validation;
    return byKey[key] ?? key;
}

/** Returns formatters for amounts in whole cents and ISO dates in the page's language. */
export function useFormat() {
    const { locale } = usePage().props;
    const euros = new Intl.NumberFormat(locale, { style: 'currency', currency: 'EUR' });
    const signedEuros = new Intl.NumberFormat(locale, {
        style: 'currency',
        currency: 'EUR',
        signDisplay: 'exceptZero',
    });
    const day = new Intl.DateTimeFormat(locale, { dateStyle: 'medium', timeZone: 'UTC' });
    const moment = new Intl.DateTimeFormat(locale, {
        dateStyle: 'medium',
        timeStyle: 'short',
        timeZone: 'Europe/Amsterdam',
    });
    return {
        money: (cents: number) => euros.format(cents / 100),
        signed: (cents: number) => signedEuros.format(cents / 100),
        date: (iso: string) => day.format(new Date(iso)),
        dateTime: (iso: string) => moment.format(new Date(iso)),
    };
}
