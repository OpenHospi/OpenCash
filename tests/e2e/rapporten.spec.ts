// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { screenshot, signInAsPenningmeester } from './session';

test('the penningmeester opens every report under Rapporten', async ({ page }, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);

    // The Rapporten group in the sidebar starts open.
    for (const [link, name] of [
        ['Grootboek', 'grootboek'],
        ['Saldibalans', 'saldibalans'],
        ['Balans', 'balans'],
        ['Staat van baten en lasten', 'staat-van-baten-en-lasten'],
        ['Kostenplaatsen', 'kostenplaatsen'],
    ] as const) {
        await page.getByRole('link', { name: link, exact: true }).click();
        await expect(page.getByRole('heading', { level: 1, name: link })).toBeVisible();
        await expect(page.getByRole('combobox', { name: 'Boekjaar' })).toBeVisible();
        if (name === 'grootboek' || name === 'saldibalans') {
            // The boekjaar before holds no bookings, so no column compares with it.
            await expect(page.getByRole('columnheader', { name: /^\d{4}-\d{4}$/ })).toHaveCount(0);
        }
        await expectNoAxeViolations(page);
        await screenshot(page, testInfo, `rapporten-${name}`);
    }

    // Exporteren hands the report to the browser as a file the server built.
    await page.getByRole('button', { name: 'Exporteren' }).click();
    const downloading = page.waitForEvent('download');
    await page.getByRole('menuitem', { name: 'CSV' }).click();
    expect((await downloading).suggestedFilename()).toMatch(/^Kostenplaatsen \d{4}-\d{4}\.csv$/);
    await page.keyboard.press('Escape');

    await page.getByRole('link', { name: '100 Algemeen' }).click();
    await expect(page.getByRole('heading', { level: 1, name: '100 Algemeen' })).toBeVisible();
    await expect(page.getByText('Geen boekingen in dit boekjaar.')).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'rapporten-kostenplaats');
});

test('the grootboek and the saldibalans show the boekjaar before beside each account', async ({ page }, testInfo) => {
    for (const [report, account, previous] of [
        ['grootboek', '0500 Algemene reserve', '€ 5.000,00'],
        ['saldibalans', '1100 Bank', '€ 9.056,17'],
    ] as const) {
        await page.goto(`/_fixtures/rapporten/${report}`);
        await expect(page.getByRole('columnheader', { name: '2025-2026' }).first()).toBeVisible();
        await expect(page.getByRole('row').filter({ hasText: account })).toContainText(previous);
        await expectNoAxeViolations(page);
        await screenshot(page, testInfo, `rapporten-${report}-vorig-jaar`);
    }
});
