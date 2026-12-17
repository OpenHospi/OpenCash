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
