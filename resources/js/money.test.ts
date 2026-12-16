// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, test } from 'vite-plus/test';

import { parseCents } from './money';

describe('parseCents', () => {
    test.each([
        ['12,50', 1250],
        ['1.250,00', 125000],
        ['1250', 125000],
        ['€ 1.250', 125000],
        ['0,29', 29],
        ['0,5', 50],
        ['1.234.567,89', 123456789],
        ['90.071.992.547.409,91', 9007199254740991],
    ])('reads Dutch %s as %i cents', (text, cents) => {
        expect(parseCents(text, 'nl')).toBe(cents);
    });

    test.each([
        ['12.50', 1250],
        ['1,250.00', 125000],
        ['0.29', 29],
    ])('reads English %s as %i cents', (text, cents) => {
        expect(parseCents(text, 'en')).toBe(cents);
    });

    test.each(['', '12.50', '1,005', '12,5x', '-12,50', ',50', '1.25,00', '12,50,00', '90.071.992.547.409,92'])(
        'refuses Dutch %j',
        (text) => {
            expect(parseCents(text, 'nl')).toBeNull();
        },
    );
});
