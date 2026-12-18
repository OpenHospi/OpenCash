// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { invoice } from './pdf';
import { screenshot, signInAsPenningmeester } from './session';

test('the penningmeester uploads an invoice, books it, sees it beside the entry and marks it current', async ({
    page,
}, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);

    await page.getByRole('link', { name: /^Documenten/ }).click();
    await expect(page.getByRole('heading', { level: 1, name: 'Documenten' })).toBeVisible();
    await expect(page.getByText('Alles is gekoppeld.')).toBeVisible();
    await expectNoAxeViolations(page);

    await page.getByRole('button', { name: 'Uploaden' }).click();
    await page
        .getByLabel('Bestanden')
        .setInputFiles({ name: 'factuur-zaalhuur.pdf', mimeType: 'application/pdf', buffer: invoice() });
    await page.getByRole('dialog').getByRole('button', { name: 'Uploaden' }).click();
    await expect(page.getByText('factuur-zaalhuur.pdf')).toBeVisible();
    await expect(page.getByRole('img', { name: 'Voorbeeld van factuur-zaalhuur.pdf' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'documenten');

    await page.getByRole('button', { name: /factuur-zaalhuur\.pdf/ }).click();
    await page.getByRole('menuitem', { name: 'Boeken vanuit document' }).click();
    await expect(page.getByRole('heading', { level: 1, name: 'Nieuwe boeking' })).toBeVisible();
    await expect(page.getByRole('img', { name: 'Voorbeeld van factuur-zaalhuur.pdf' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'boeking-vanuit-document');

    const category = page.getByRole('combobox', { name: /Categorie/ }).first();
    await category.fill('4010');
    await page.getByRole('option', { name: /4010/ }).click();
    await page
        .getByRole('textbox', { name: /Bedrag/ })
        .first()
        .fill('600');
    await page.getByLabel('Omschrijving').fill('Zaalhuur');
    await page.getByRole('button', { name: 'Boeken' }).click();

    await expect(page.getByRole('heading', { level: 1, name: 'Boekingen' })).toBeVisible();
    await page
        .getByRole('link', { name: /Zaalhuur|0001/ })
        .first()
        .click();
    await expect(page.getByRole('img', { name: 'Voorbeeld van factuur-zaalhuur.pdf' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'boeking-met-document');

    // The archive says until when the invoice is kept; a contract still running stays longer.
    await page.getByRole('link', { name: /^Documenten/ }).click();
    await page.getByRole('tab', { name: 'Archief' }).click();
    await expect(page.getByText(/Bewaren tot .* \(7 jaar na het boekjaar\)/)).toBeVisible();
    await page.getByRole('button', { name: 'Actueel tot' }).click();
    const dialog = page.getByRole('dialog');
    await dialog.getByRole('checkbox', { name: 'Nog lopend' }).click();
    await expect(dialog.getByLabel('Actueel tot en met')).toBeDisabled();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'document-actueel-tot');
    await dialog.getByRole('button', { name: 'Opslaan' }).click();
    await expect(page.getByText('Bewaren zolang het document actueel is')).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'document-nog-lopend');
});
