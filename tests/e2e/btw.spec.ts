// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { authenticator, invite, screenshot } from './session';

test('the penningmeester records the btw status and turns on boekverkoop', async ({ page }, testInfo) => {
    test.setTimeout(120_000);
    const { link } = invite(testInfo);
    await authenticator(page, { transport: 'internal' });

    await page.goto(link);
    await page.getByRole('button', { name: 'Passkey aanmaken' }).click();
    await page.getByRole('button', { name: 'Downloaden' }).click();
    await page.getByRole('button', { name: 'Verder naar OpenCash' }).click();
    await page.getByRole('link', { name: 'Instellingen' }).click();
    await page.getByRole('link', { name: 'Btw en vpb' }).click();

    await expect(page.getByRole('heading', { level: 2, name: 'Btw en vpb' })).toBeVisible();
    await expect(page.getByRole('cell', { name: 'Niet btw-plichtig' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'btw-en-vpb');

    await page.getByRole('button', { name: 'Status vastleggen' }).click();
    await expect(page.getByText('Kies een ingangsdatum.')).toBeVisible();
    await expectNoAxeViolations(page);

    const boekverkoop = page.getByRole('switch', { name: 'Boekverkoop' });
    await boekverkoop.click();
    await expect(boekverkoop).toBeChecked();
    await page.reload();
    await expect(page.getByRole('switch', { name: 'Boekverkoop' })).toBeChecked();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'btw-en-vpb-boekverkoop');
});
