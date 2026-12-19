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
