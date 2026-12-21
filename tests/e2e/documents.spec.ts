// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { invoice } from './pdf';
import { answered, clickThrough, screenshot, signInAsPenningmeester } from './session';

test('the penningmeester uploads an invoice, books it, sees it beside the entry and marks it current', async ({
    page,
}, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);

    await clickThrough(page, page.getByRole('link', { name: /^Documenten/ }));
    await expect(page.getByRole('heading', { level: 1, name: 'Documenten' })).toBeVisible();
    await expect(page.getByText('Alles is gekoppeld.')).toBeVisible();
    await expectNoAxeViolations(page);

    await page.getByRole('button', { name: 'Uploaden' }).click();
    await page
        .getByLabel('Bestanden')
        .setInputFiles({ name: 'factuur-zaalhuur.pdf', mimeType: 'application/pdf', buffer: invoice() });
    const uploaded = answered(page, '/documenten');
    await page.getByRole('dialog').getByRole('button', { name: 'Uploaden' }).click();
    await uploaded;
    // The list shows no picture of the document; its name opens the pages OpenCash draws.
    await expect(page.getByRole('button', { name: 'factuur-zaalhuur.pdf', exact: true })).toBeVisible();
    await expect(page.getByRole('img', { name: 'Voorbeeld van factuur-zaalhuur.pdf' })).toHaveCount(0);
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'documenten');
    await page.getByRole('button', { name: 'factuur-zaalhuur.pdf', exact: true }).click();
    const view = page.getByRole('dialog', { name: 'factuur-zaalhuur.pdf' });
    await expect(view.getByRole('img', { name: 'Voorbeeld van factuur-zaalhuur.pdf' })).toBeVisible();
    // The sheet fades in by a transition that may not have started yet when the scan looks.
    await expect(view).toHaveCSS('opacity', '1');
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'document-bekijken');
    await page.keyboard.press('Escape');
    await expect(view).toBeHidden();

    await page.getByRole('button', { name: 'Acties voor factuur-zaalhuur.pdf' }).click();
    await clickThrough(page, page.getByRole('menuitem', { name: 'Boeken vanuit document' }));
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
    await clickThrough(page, page.getByRole('button', { name: 'Boeken' }));

    await expect(page.getByRole('heading', { level: 1, name: 'Boekingen' })).toBeVisible();
    await clickThrough(page, page.getByRole('link', { name: /Zaalhuur|0001/ }).first());
    await expect(page.getByRole('img', { name: 'Voorbeeld van factuur-zaalhuur.pdf' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'boeking-met-document');

    // The archive says until when the invoice is kept; a contract still running stays longer.
    await clickThrough(page, page.getByRole('link', { name: /^Documenten/ }));
    await page.getByRole('tab', { name: 'Archief' }).click();
    const row = page.getByRole('row', { name: /factuur-zaalhuur\.pdf/ });
    // The entry's date and the date it is kept until.
    await expect(row.getByRole('cell').filter({ hasText: /^\d{1,2} \S+ \d{4}$/ })).toHaveCount(2);
    await row.getByRole('button', { name: 'Acties voor factuur-zaalhuur.pdf' }).click();
    await page.getByRole('menuitem', { name: 'Actueel tot instellen' }).click();
    const dialog = page.getByRole('dialog');
    await dialog.getByRole('checkbox', { name: 'Nog lopend' }).click();
    await expect(dialog.getByLabel('Actueel tot en met')).toBeDisabled();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'document-actueel-tot');
    await clickThrough(page, dialog.getByRole('button', { name: 'Opslaan' }));
    await expect(row.getByRole('cell').filter({ hasText: /^Lopend$/ })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'document-nog-lopend');
});

test('a booking from a document starts on its typed date and amount and says whether the lines match it', async ({
    page,
}, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);

    await page.getByRole('link', { name: /^Documenten/ }).click();
    await expect(page.getByRole('heading', { level: 1, name: 'Documenten' })).toBeVisible();
    await page.getByRole('button', { name: 'Uploaden' }).click();
    const upload = page.getByRole('dialog');
    await upload
        .getByLabel('Bestanden')
        .setInputFiles({ name: 'bon-supermarkt.pdf', mimeType: 'application/pdf', buffer: invoice('Bon 34,95') });
    await upload.getByRole('textbox', { name: 'Bedrag' }).fill('34,95');
    await upload.getByLabel('Datum').fill('2026-10-04');
    await upload.getByRole('button', { name: 'Uploaden' }).click();
    await expect(upload).toBeHidden();

    await page.getByRole('button', { name: 'Acties voor bon-supermarkt.pdf' }).click();
    await page.getByRole('menuitem', { name: 'Boeken vanuit document' }).click();
    await expect(page.getByRole('heading', { level: 1, name: 'Nieuwe boeking' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Datum', exact: true })).toHaveText('4 oktober 2026');
    const amounts = page.getByRole('textbox', { name: /Bedrag/ });
    await expect(amounts.first()).toHaveValue('34,95');
    await expect(page.getByText('Totaal op document')).toBeVisible();
    await expect(page.getByText('Klopt met het document')).toBeVisible();
    await expectNoAxeViolations(page);

    // A line that falls short says by how much, and a new line proposes what is missing.
    await amounts.first().fill('22,45');
    await expect(page.getByText('Verschilt € 12,50 met het document')).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'boeking-verschilt-met-document');
    await page.getByRole('button', { name: 'Regel toevoegen' }).click();
    await expect(amounts.nth(1)).toHaveValue('12,50');
    await expect(page.getByText('Klopt met het document')).toBeVisible();
});
