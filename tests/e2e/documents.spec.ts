// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { screenshot, signInAsPenningmeester } from './session';

/** A synthetic one-page PDF invoice with one line of text. */
function invoice() {
    const stream = 'BT /F1 18 Tf 30 120 Td (Factuur zaalhuur 600,00) Tj ET';
    const objects = [
        '<< /Type /Catalog /Pages 2 0 R >>',
        '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
        '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 420 300] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>',
        `<< /Length ${stream.length} >>\nstream\n${stream}\nendstream`,
        '<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>',
    ];
    let out = '%PDF-1.4\n';
    const offsets = objects.map((object, index) => {
        const offset = out.length;
        out += `${index + 1} 0 obj\n${object}\nendobj\n`;
        return offset;
    });
    const xref = out.length;
    out += `xref\n0 ${objects.length + 1}\n0000000000 65535 f \n`;
    out += offsets.map((offset) => `${String(offset).padStart(10, '0')} 00000 n \n`).join('');
    out += `trailer\n<< /Size ${objects.length + 1} /Root 1 0 R >>\nstartxref\n${xref}\n%%EOF\n`;
    return Buffer.from(out, 'latin1');
}

test('the penningmeester uploads an invoice, books it and sees it beside the entry', async ({ page }, testInfo) => {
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
});
