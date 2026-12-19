// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

// `Intl.NumberFormat` puts a no-break space between € and the number, which `\s` matches and a
// plain space does not.

/** Reads the cents of the Dutch euro amount that ends a text, such as "Boekverlies € 1.080,00". */
export function euroCents(text: string): number {
    const match = /(-?)€\s([\d.]+),(\d{2})$/.exec(text);
    if (!match) throw new Error(`no euro amount in "${text}"`);
    const cents = Number(match[2].replaceAll('.', '')) * 100 + Number(match[3]);
    return match[1] ? -cents : cents;
}

/** Writes cents as an amount for an input, such as "1180,00". */
export function euroInput(cents: number): string {
    const whole = Math.trunc(Math.abs(cents) / 100);
    return `${cents < 0 ? '-' : ''}${whole},${String(Math.abs(cents) % 100).padStart(2, '0')}`;
}
