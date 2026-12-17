// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

/**
 * Reads an amount in euros as the given locale writes it ("1.250,00" in Dutch, "1,250.00" in English)
 * and returns it in whole cents, or null when the text is no amount. A leading minus is read only
 * when `signed` allows it.
 *
 * The text is read digit by digit, never through a float, and a separator must stand where the
 * locale puts it: Dutch "12.50" is refused, because it reads as 1250 with a misplaced group separator.
 */
export function parseCents(text: string, locale: string, signed = false): number | null {
    const parts = new Intl.NumberFormat(locale).formatToParts(12345.6);
    const group = parts.find((part) => part.type === 'group')?.value ?? '';
    const decimal = parts.find((part) => part.type === 'decimal')?.value ?? '.';

    const bare = text.replace(/[\s€]/g, '');
    const negative = signed && /^[-−]/.test(bare);
    const [whole = '', fraction = '', ...rest] = (negative ? bare.slice(1) : bare).split(decimal);
    const grouped = whole.split(group);
    const wellGrouped = grouped.every((digits, i) => (i === 0 ? /^\d{1,3}$/ : /^\d{3}$/).test(digits));
    if (rest.length > 0 || !/^\d{0,2}$/.test(fraction) || !(/^\d+$/.test(whole) || wellGrouped)) {
        return null;
    }

    const cents = Number(grouped.join('') + fraction.padEnd(2, '0'));
    if (!Number.isSafeInteger(cents)) {
        return null;
    }
    return negative ? -cents : cents;
}

/**
 * Returns the btw inside an amount that includes it, `incl × percent / (100 + percent)` in whole
 * cents with a half cent up, as the form proposes it before the penningmeester types the invoice's
 * amount. The server computes the amount it books itself.
 */
// NOTE: Uitvoeringsbesluit OB 1968 art. 5a: the tax is rounded arithmetically to cents, the same
// rule as BtwTarief::btw_in on the server.
export function btwIn(incl: number, percent: number): number {
    const divisor = 100 + percent;
    return Math.floor((2 * incl * percent + divisor) / (2 * divisor));
}
