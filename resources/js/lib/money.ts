// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

/**
 * Formats whole cents as euros in `locale`, with the sign before the euro sign in every language
 * ("-€ 912,40"), as Dutch bookkeeping writes it; `plus` also marks a positive amount.
 */
export function euros(locale: string, cents: number, plus = false): string {
    const sign = cents < 0 ? '-' : plus && cents > 0 ? '+' : '';
    return sign + new Intl.NumberFormat(locale, { style: 'currency', currency: 'EUR' }).format(Math.abs(cents) / 100);
}

/** Formats cents the server rounded to whole euros as euros without cents ("-€ 912"), signed as {@link euros}. */
export function wholeEuros(locale: string, cents: number): string {
    const sign = cents < 0 ? '-' : '';
    return (
        sign +
        new Intl.NumberFormat(locale, { style: 'currency', currency: 'EUR', maximumFractionDigits: 0 }).format(
            Math.abs(cents) / 100,
        )
    );
}
