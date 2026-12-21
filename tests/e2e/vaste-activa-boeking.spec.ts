// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, type Page, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { clickThrough, screenshot, signInAsPenningmeester } from './session';

/** Checks the page with axe on a desktop and on a phone. */
async function axeWide(page: Page) {
    await expectNoAxeViolations(page);
    await page.setViewportSize({ width: 390, height: 844 });
    await expectNoAxeViolations(page);
    await page.setViewportSize({ width: 1440, height: 900 });
}

async function geldUit(page: Page, account: string, amount: string, description: string) {
    await page.goto('/boekingen/nieuw');
    const category = page.getByRole('combobox', { name: /Categorie/ }).first();
    await category.fill(account);
    await page.getByRole('option', { name: new RegExp(account) }).click();
    await page.getByLabel('Omschrijving').fill(description);
    const amountField = page.getByRole('textbox', { name: /Bedrag/ }).first();
    await amountField.fill(amount);
    await amountField.blur();
    return { category, amountField };
}

test('the penningmeester makes a fixed asset with the booking that buys it', async ({ page }, testInfo) => {
    test.setTimeout(300_000);
    await page.setViewportSize({ width: 1440, height: 900 });
    await signInAsPenningmeester(page, testInfo);

    // No grens yet: the page asks for it in one line, and the form shows no hints.
    await page.goto('/vaste-activa');
    await expect(page.getByText('Geen activeringsgrens ingesteld')).toBeVisible();
    await page.getByRole('button', { name: 'Instellen' }).click();
    const settings = page.getByRole('dialog');
    await settings.getByRole('textbox', { name: 'Activeringsgrens' }).fill('450');
    await settings.getByRole('spinbutton', { name: /Standaard levensduur/ }).fill('5');
    await clickThrough(settings.getByRole('button', { name: 'Opslaan' }));
    await expect(page.getByText('Activeren vanaf € 450,00')).toBeVisible();

    // Geld uit on 0100 above the grens: the line makes the asset, its name from the description.
    await geldUit(page, '0100', '1.200', 'Geluidsinstallatie');
    await expect(page.getByRole('group', { name: 'Activum maken' })).toBeVisible();
    await expect(page.getByRole('textbox', { name: 'Naam activum' })).toHaveValue('Geluidsinstallatie');
    await expect(page.getByRole('spinbutton', { name: 'Jaren' })).toHaveValue('5');
    await axeWide(page);
    await screenshot(page, testInfo, 'activum-in-de-boeking');
    await clickThrough(page.getByRole('button', { name: 'Boeken', exact: true }));
    await expect(page.getByRole('heading', { level: 1, name: 'Boekingen' })).toBeVisible();
    await page.goto('/vaste-activa');
    await expect(page.getByRole('rowheader', { name: /^Geluidsinstallatie / })).toBeVisible();
    await expect(page.getByText('Nog geen activum')).toHaveCount(0);

    // Under the grens on 0100: a hint that offers 4040, and no asset.
    const { category, amountField } = await geldUit(page, '0100', '200', 'Statafels');
    await expect(page.getByText('Onder de activeringsgrens van € 450,00.')).toBeVisible();
    await expect(page.getByRole('group', { name: 'Activum maken' })).toHaveCount(0);
    await axeWide(page);
    await screenshot(page, testInfo, 'activum-onder-de-grens');
    await page.getByRole('button', { name: /^Op 4040 / }).click();
    await expect(category).toHaveValue(/4040/);

    // At the grens on 4040: a hint that offers 0100.
    await amountField.fill('1.200');
    await amountField.blur();
    await expect(page.getByText('Boven de activeringsgrens van € 450,00.')).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'activum-boven-de-grens');

    // People decide: 200 on 0100 books, and waits under Nog geen activum with its way to the costs.
    await geldUit(page, '0100', '200', 'Statafels');
    await clickThrough(page.getByRole('button', { name: 'Boeken', exact: true }));
    await expect(page.getByRole('heading', { level: 1, name: 'Boekingen' })).toBeVisible();
    await page.goto('/vaste-activa');
    await expect(page.getByRole('heading', { level: 2, name: /Nog geen activum/ })).toBeVisible();
    await expect(page.getByText('Onder de grens')).toBeVisible();
    await expect(page.getByRole('link', { name: 'Naar kosten' })).toBeVisible();
    await axeWide(page);
    await screenshot(page, testInfo, 'activum-nog-geen');
    await clickThrough(page.getByRole('link', { name: 'Naar kosten' }));
    await expect(page.getByRole('heading', { level: 1, name: /^Boeking \d{4}-\d{4} corrigeren$/ })).toBeVisible();
});

test('a line booked without its asset gets one from the register', async ({ page }, testInfo) => {
    test.setTimeout(300_000);
    await page.setViewportSize({ width: 1440, height: 900 });
    await signInAsPenningmeester(page, testInfo);

    // A memoriaal on 0100 makes no asset, so the line waits in the register.
    await page.goto('/boekingen/nieuw');
    await page.getByRole('tab', { name: 'Memoriaal' }).click();
    const accounts = page.getByRole('combobox', { name: /Rekening/ });
    await accounts.nth(0).fill('0100');
    await page.getByRole('option', { name: /0100/ }).click();
    await accounts.nth(1).fill('1100');
    await page.getByRole('option', { name: /1100/ }).click();
    await page.getByRole('textbox', { name: /Debet/ }).first().fill('1.200');
    await page
        .getByRole('textbox', { name: /Credit/ })
        .nth(1)
        .fill('1.200');
    await page.getByLabel('Omschrijving').fill('Geluidsinstallatie');
    await clickThrough(page.getByRole('button', { name: 'Boeken', exact: true }));
    await expect(page.getByRole('cell', { name: /Geluidsinstallatie/ })).toBeVisible();

    await page.goto('/vaste-activa');
    await page.getByRole('button', { name: 'Activum maken van regel Geluidsinstallatie' }).click();
    const dialog = page.getByRole('dialog');
    await expect(dialog.getByRole('textbox', { name: 'Naam' })).toHaveValue('Geluidsinstallatie');
    // The line has no kostenplaats, so the dialog asks one instead of guessing.
    await expect(dialog.getByRole('combobox', { name: 'Kostenplaats' })).toHaveValue('');
    // Not btw-plichtig: no btw to state.
    await expect(dialog.getByRole('textbox', { name: 'Btw op de aankoop' })).toHaveCount(0);
    await axeWide(page);
    await screenshot(page, testInfo, 'activum-maken');
    await dialog.getByRole('combobox', { name: 'Kostenplaats' }).fill('100');
    await page.getByRole('option', { name: /^100 Algemeen/ }).click();
    await dialog.getByRole('spinbutton', { name: 'Levensduur in jaren' }).fill('5');
    await clickThrough(dialog.getByRole('button', { name: 'Activum maken' }));
    await expect(page.getByRole('rowheader', { name: /^Geluidsinstallatie / })).toBeVisible();
    await expect(page.getByRole('heading', { level: 2, name: /Nog geen activum/ })).toHaveCount(0);
});
