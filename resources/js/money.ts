// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

/** The group and decimal separators of `locale`, "." and "," in Dutch. */
function separators(locale: string): { group: string; decimal: string } {
    const parts = new Intl.NumberFormat(locale).formatToParts(12345.6);

    return {
        group: parts.find((part) => part.type === 'group')?.value ?? '',
        decimal: parts.find((part) => part.type === 'decimal')?.value ?? '.',
    };
}

/**
 * Reads an amount in euros as the given locale writes it ("1.250,00" in Dutch, "1,250.00" in English)
 * and returns it in whole cents, or null when the text is no amount. A leading minus is read only
 * when `signed` allows it.
 *
 * The text is read digit by digit, never through a float. A lone group separator before one or two
 * digits, with no decimal separator, is read as the decimal point (Dutch "12.5" is 12,50, "1.250" stays
 * 1.250). Decimals past the cents are rounded half away from zero ("1,005" is 1,01).
 */
// NOTE: #1041 (owner, 2026-12-19): the field tidies what it can read instead of refusing it.
export function parseCents(text: string, locale: string, signed = false): number | null {
    const { group, decimal } = separators(locale);
    const bare = text.replace(/[\s€]/g, '');
    const negative = signed && /^[-−]/.test(bare);
    let body = negative ? bare.slice(1) : bare;
    const halves = group === '' ? [] : body.split(group);
    if (!body.includes(decimal) && halves.length === 2 && /^\d{1,2}$/.test(halves[1])) {
        body = halves.join(decimal);
    }
    const [whole = '', fraction = '', ...rest] = body.split(decimal);
    const grouped = whole.split(group);
    const wellGrouped = grouped.every((digits, i) => (i === 0 ? /^\d{1,3}$/ : /^\d{3}$/).test(digits));
    if (rest.length > 0 || !/^\d*$/.test(fraction) || !(/^\d+$/.test(whole) || wellGrouped)) {
        return null;
    }

    const up = fraction.length > 2 && fraction[2] >= '5';
    const cents = Number(grouped.join('') + fraction.slice(0, 2).padEnd(2, '0')) + (up ? 1 : 0);
    if (!Number.isSafeInteger(cents)) {
        return null;
    }
    return negative ? -cents : cents;
}

/**
 * Reads a number of hours as the locale writes it, by the same rules as an amount ("1.000,5" and
 * "12.5" in Dutch), and returns it in whole minutes, a half minute up; null when the text is no number.
 */
export function parseMinutes(text: string, locale: string): number | null {
    const hundredths = parseCents(text, locale);

    return hundredths === null ? null : Math.round((hundredths * 3) / 5);
}

/**
 * Returns whether the text typed in an amount field may stand: only digits, the two separators and,
 * when `signed`, a leading minus, and at most two digits after the decimal separator.
 */
export function typedAmount(text: string, locale: string, signed = false): boolean {
    const { decimal } = separators(locale);
    if (!(signed ? /^[-−]?[\d.,]*$/ : /^[\d.,]*$/).test(text)) {
        return false;
    }
    const [, fraction, ...rest] = text.split(decimal);

    return rest.length === 0 && (fraction === undefined || /^\d{0,2}$/.test(fraction));
}

/** Writes `cents` as `locale` writes euros, with two decimals: "1.250,00" in Dutch. */
export function formatCents(cents: number, locale: string): string {
    return new Intl.NumberFormat(locale, { minimumFractionDigits: 2, maximumFractionDigits: 2 }).format(cents / 100);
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
