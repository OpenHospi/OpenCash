// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { describe, expect, test } from 'vite-plus/test';

import { btwIn, parseCents } from './money';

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

describe('parseCents signed', () => {
    test.each([
        ['-12,50', -1250],
        ['−1.250,00', -125000],
        ['€ -0,29', -29],
        ['12,50', 1250],
    ])('reads Dutch %s as %i cents', (text, cents) => {
        expect(parseCents(text, 'nl', true)).toBe(cents);
    });

    test.each(['-', '--12', '12-', '-12.50'])('refuses Dutch %j', (text) => {
        expect(parseCents(text, 'nl', true)).toBeNull();
    });
});

describe('btwIn', () => {
    test.each([
        [12100, 21, 2100],
        [1000, 9, 83],
        [10900, 9, 900],
        [1000, 21, 174],
        [100, 21, 17],
        [0, 21, 0],
    ])('finds the btw in %i cents at %i%% as %i cents', (incl, percent, btw) => {
        expect(btwIn(incl, percent)).toBe(btw);
    });
});
