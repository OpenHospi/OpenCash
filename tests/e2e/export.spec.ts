// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { authenticator, clickThrough, invite, screenshot } from './session';

test('the penningmeester downloads the full export of the boekjaar', async ({ page }, testInfo) => {
    test.setTimeout(120_000);
    const { link } = invite(testInfo);
    await authenticator(page, { transport: 'internal' });

    await page.goto(link);
    await page.getByRole('button', { name: 'Passkey aanmaken' }).click();
    await page.getByRole('button', { name: 'Downloaden' }).click();
    await page.getByRole('button', { name: 'Verder naar OpenCash' }).click();
    await page.getByRole('link', { name: 'Instellingen' }).click();
    await clickThrough(page.getByRole('link', { name: 'Export en opzeggen' }));

    await expect(page.getByRole('heading', { level: 2, name: 'Export en opzeggen' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'export');

    const download = page.waitForEvent('download');
    await page.getByRole('link', { name: 'Downloaden' }).click();
    expect((await download).suggestedFilename()).toMatch(/^OpenCash \d{4}(-\d{4})?\.zip$/);
});
