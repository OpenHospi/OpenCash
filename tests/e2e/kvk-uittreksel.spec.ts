// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { screenshot } from './session';

test('a pending vereniging picks its KvK extract on the overview card', async ({ page }, testInfo) => {
    await page.goto('/_fixtures/home?banner=pending');
    await expect(page.getByRole('button', { name: 'KvK-uittreksel uploaden' })).toHaveAttribute(
        'href',
        '/home#kvk-uittreksel',
    );
    const card = page.locator('#kvk-uittreksel');
    await expect(card.getByRole('heading', { level: 2, name: 'Sneller goedgekeurd?' })).toBeVisible();
    const upload = card.getByRole('button', { name: 'Controleren' });
    await expect(upload).toBeDisabled();

    await card.getByLabel('Kies de PDF of sleep hem hierheen').setInputFiles({
        name: 'uittreksel.pdf',
        mimeType: 'application/pdf',
        buffer: Buffer.from('%PDF-1.7\n'),
    });
    await expect(card.getByText('uittreksel.pdf')).toBeVisible();
    await expect(upload).toBeEnabled();
    await expect(card.getByRole('link', { name: 'Uittreksel bestellen bij KVK' })).toHaveAttribute(
        'href',
        /^https:\/\/www\.kvk\.nl\//,
    );
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'kvk-uittreksel');
});

test('the card names the one reason the last extract did not pass', async ({ page }, testInfo) => {
    await page.goto('/_fixtures/home?banner=pending&kvk=other_legal_form');
    await expect(
        page.locator('#kvk-uittreksel').getByText('Volgens dit uittreksel is dit geen vereniging.'),
    ).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'kvk-uittreksel-afgekeurd');

    await page.goto('/_fixtures/home');
    await expect(page.locator('#kvk-uittreksel')).toHaveCount(0);
});
