// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, test } from 'vite-plus/test';

import en from './lang/en';
import nl from './lang/nl';
import { recoveryCodesFile } from './recovery-codes';

describe('recoveryCodesFile', () => {
    const codes = ['AAAAABBBBBCCCCC', 'DDDDDEEEEEFFFFF'];
    const today = new Date(2026, 11, 16);

    test('names the vereniging, the date and every code in Dutch', () => {
        expect(recoveryCodesFile(nl, 'nl', 'Studievereniging Proef', codes, today)).toEqual({
            name: 'opencash-herstelcodes-2026-12-16.txt',
            text: 'OpenCash herstelcodes\nVereniging: Studievereniging Proef\nDatum: 16 december 2026\n\nElke code werkt één keer.\n\nAAAAABBBBBCCCCC\nDDDDDEEEEEFFFFF\n',
        });
    });

    test('names the vereniging, the date and every code in English', () => {
        expect(recoveryCodesFile(en, 'en', 'Studievereniging Proef', codes, today)).toEqual({
            name: 'opencash-recovery-codes-2026-12-16.txt',
            text: 'OpenCash recovery codes\nVereniging: Studievereniging Proef\nDate: December 16, 2026\n\nEach code works once.\n\nAAAAABBBBBCCCCC\nDDDDDEEEEEFFFFF\n',
        });
    });

    test('leaves the vereniging out while a signup has not named it yet', () => {
        expect(recoveryCodesFile(nl, 'nl', null, codes, today).text).toBe(
            'OpenCash herstelcodes\nDatum: 16 december 2026\n\nElke code werkt één keer.\n\nAAAAABBBBBCCCCC\nDDDDDEEEEEFFFFF\n',
        );
    });
});
