// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { describe, expect, test } from 'vite-plus/test';

import { bankTransactionFamilyLabel } from './lang';
import en from './lang/en';
import nl from './lang/nl';
import { bankTransactionFamilies } from './lib/bank-transaction-codes';

describe('bankTransactionFamilyLabel', () => {
    test('labels every family of the ISO 20022 external code set in both languages', () => {
        for (const family of bankTransactionFamilies) {
            expect(bankTransactionFamilyLabel(nl, family)).not.toBe(family);
            expect(bankTransactionFamilyLabel(en, family)).not.toBe(family);
        }
    });

    test('labels a received credit transfer', () => {
        expect(bankTransactionFamilyLabel(nl, 'RCDT')).toBe('Inkomende overboeking');
        expect(bankTransactionFamilyLabel(en, 'RCDT')).toBe('Incoming transfer');
    });

    test('shows a code the external code set does not list as the code', () => {
        expect(bankTransactionFamilyLabel(nl, 'ZZZZ')).toBe('ZZZZ');
    });
});
