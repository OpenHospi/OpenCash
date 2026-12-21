// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from './test';

import { expectNoAxeViolations } from './axe';
import { clickThrough, screenshot, signInAsPenningmeester } from './session';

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
        await clickThrough(page.getByRole('link', { name: link, exact: true }));
        await expect(page.getByRole('heading', { level: 1, name: link })).toBeVisible();
        await expect(page.locator('header').getByRole('button', { name: /^Boekjaar \d{4}-\d{4}$/ })).toBeVisible();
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

    await clickThrough(page.getByRole('link', { name: '100 Algemeen' }));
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

test('the receivable card opens the saldibalans of the debiteuren', async ({ page }, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);
    await page.getByRole('link', { name: 'Boekingen' }).click();
    await page.getByRole('link', { name: 'Beginbalans', exact: true }).click();
    await page.getByRole('textbox', { name: /Beginsaldo 1100 / }).fill('1.000');
    await page.getByRole('textbox', { name: /Beginsaldo 1200 / }).fill('450');
    await page.getByRole('textbox', { name: /Beginsaldo 0500 / }).fill('1.450');
    await clickThrough(page.getByRole('button', { name: 'Boeken' }));
    await expect(page.getByRole('link', { name: /^Boeking \d{4}-0001$/ })).toBeVisible();

    await page.getByRole('link', { name: 'Overzicht', exact: true }).click();
    await clickThrough(page.getByRole('link', { name: 'Te ontvangen openen' }));
    await expect(page).toHaveURL(/saldibalans\?boekjaar=\d+&rekeningen=debiteuren$/);
    await expect(page.getByRole('link', { name: /Rekening 1200 Debiteuren openen/ })).toBeVisible();
    await expect(page.getByRole('link', { name: /Rekening 1100/ })).toHaveCount(0);
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'rapporten-saldibalans-debiteuren');

    await clickThrough(page.getByRole('link', { name: 'Filter Debiteuren weghalen' }));
    await expect(page).toHaveURL(/saldibalans\?boekjaar=\d+$/);
    await expect(page.getByRole('link', { name: /Rekening 1100/ })).toBeVisible();
});

test('the penningmeester downloads the ALV-overzicht as one PDF', async ({ page }, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);

    await clickThrough(page.getByRole('link', { name: 'ALV-overzicht', exact: true }));
    await expect(page.getByRole('heading', { level: 1, name: 'ALV-overzicht' })).toBeVisible();
    await expect(page.getByText('Concept', { exact: true })).toBeVisible();
    await expect(page.getByRole('listitem').filter({ hasText: 'Een pagina om te tekenen' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'rapporten-alv-overzicht');

    // The menu offers only the PDF and the workbook.
    await page.getByRole('button', { name: 'Exporteren' }).click();
    await expect(page.getByRole('menuitem', { name: 'CSV' })).toHaveCount(0);
    const downloading = page.waitForEvent('download');
    await page.getByRole('menuitem', { name: 'PDF' }).click();
    expect((await downloading).suggestedFilename()).toMatch(/^ALV-overzicht \d{4}-\d{4}\.pdf$/);
});
