// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { describe, expect, test } from 'vite-plus/test';

import { btwIn, formatCents, parseCents, parseMinutes, typedAmount } from './money';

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
        // #1041: a lone dot before one or two digits is the decimal point.
        ['12.5', 1250],
        ['12.50', 1250],
        ['1.250', 125000],
        // #1041: decimals past the cents round half away from zero.
        ['1,005', 101],
        ['1,0049', 100],
        ['1.222,0200', 122202],
        ['1.222,0220', 122202],
        ['0,995', 100],
    ])('reads Dutch %s as %i cents', (text, cents) => {
        expect(parseCents(text, 'nl')).toBe(cents);
    });

    test.each([
        ['12.50', 1250],
        ['1,250.00', 125000],
        ['0.29', 29],
        ['12,5', 1250],
        ['1,250', 125000],
        ['1,005', 100500],
        ['1.005', 101],
        ['1,222.0220', 122202],
    ])('reads English %s as %i cents', (text, cents) => {
        expect(parseCents(text, 'en')).toBe(cents);
    });

    test.each(['', '12,5x', '-12,50', ',50', '1.25,00', '12,50,00', '1.2.5', '90.071.992.547.409,92'])(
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
        ['-12.50', -1250],
        ['-1,005', -101],
    ])('reads Dutch %s as %i cents', (text, cents) => {
        expect(parseCents(text, 'nl', true)).toBe(cents);
    });

    test.each(['-', '--12', '12-', '-1.2.5'])('refuses Dutch %j', (text) => {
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

describe('typedAmount', () => {
    test.each(['', '1', '1.222', '1.222,0', '1.222,02', '12.505', '12.'])('lets Dutch %j stand', (text) => {
        expect(typedAmount(text, 'nl')).toBe(true);
    });

    test.each(['1.222,022', '12,5,0', '12a', '€12', '-12', '1 250'])('refuses Dutch %j', (text) => {
        expect(typedAmount(text, 'nl')).toBe(false);
    });

    test.each(['1,222.02', '12.5', '1,222'])('lets English %j stand', (text) => {
        expect(typedAmount(text, 'en')).toBe(true);
    });

    test.each(['1,222.022', '12.5.0'])('refuses English %j', (text) => {
        expect(typedAmount(text, 'en')).toBe(false);
    });

    test.each(['-', '-12,50', '−3'])('lets a signed Dutch %j stand', (text) => {
        expect(typedAmount(text, 'nl', true)).toBe(true);
    });

    test.each(['1-', '--1', '-12,505'])('refuses a signed Dutch %j', (text) => {
        expect(typedAmount(text, 'nl', true)).toBe(false);
    });
});

describe('formatCents', () => {
    test.each([
        [125000, 'nl', '1.250,00'],
        [1250, 'nl', '12,50'],
        [101, 'nl', '1,01'],
        [125000, 'en', '1,250.00'],
        [-1250, 'nl', '-12,50'],
    ])('writes %i cents in %s as %s', (cents, locale, text) => {
        expect(formatCents(cents, locale)).toBe(text);
    });
});

describe('parseMinutes', () => {
    test.each([
        ['1.000', 'nl', 60000],
        ['1.000,5', 'nl', 60030],
        ['12,5', 'nl', 750],
        ['12.5', 'nl', 750],
        ['0,01', 'nl', 1],
        ['1,000.5', 'en', 60030],
        ['12.5', 'en', 750],
    ])('reads %s hours in %s as %i minutes', (text, locale, minutes) => {
        expect(parseMinutes(text, locale)).toBe(minutes);
    });

    test.each(['', 'twaalf', '1.2.5', '12,5,0', '-3'])('refuses Dutch %j', (text) => {
        expect(parseMinutes(text, 'nl')).toBeNull();
    });
});
