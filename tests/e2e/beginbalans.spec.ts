// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { invoice } from './pdf';
import { screenshot, signInAsPenningmeester } from './session';

test('the penningmeester enters the beginbalans once and reads it back', async ({ page }, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);

    await page.getByRole('link', { name: 'Boekingen' }).click();
    await page.getByRole('button', { name: 'Beginbalans', exact: true }).click();
    await expect(page.getByRole('heading', { level: 1, name: /^Beginbalans / })).toBeVisible();
    await expectNoAxeViolations(page);

    // Boeken waits until debet and credit are equal.
    const book = page.getByRole('button', { name: 'Boeken' });
    await page.getByRole('textbox', { name: /Beginsaldo 1100 / }).fill('1.250,00');
    await page.getByRole('textbox', { name: /Beginsaldo 0500 / }).fill('1.000');
    await expect(page.getByText('Verschil € 250,00')).toBeVisible();
    await expect(book).toBeDisabled();
    await page.getByRole('textbox', { name: /Beginsaldo 0510 / }).fill('250');
    await expect(page.getByText('In balans')).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'beginbalans');
    await book.click();

    await expect(page.getByRole('link', { name: /^Boeking \d{4}-0001$/ })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Boeken' })).toHaveCount(0);
    await expect(page.getByRole('cell', { name: '€ 1.250,00', exact: true })).toBeVisible();
    await expectNoAxeViolations(page);

    // The signed balans of the year before goes with the opening entry.
    await page.getByRole('button', { name: 'Document toevoegen' }).click();
    await page
        .getByLabel('Nieuw bestand')
        .setInputFiles({ name: 'balans-vorig-jaar.pdf', mimeType: 'application/pdf', buffer: invoice('Balans 2025') });
    await page.getByRole('dialog').getByRole('button', { name: 'Document toevoegen' }).click();
    await expect(page.getByRole('img', { name: 'Voorbeeld van balans-vorig-jaar.pdf' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'beginbalans-geboekt');
});

/** A synthetic XAF 4.0 file of boekjaar 2025-2026, the year before the vereniging's first boekjaar in OpenCash. */
function auditfile() {
    const account = (id: string, name: string, type: 'B' | 'P', rgs?: string) =>
        `<ledgerAccount><accID>${id}</accID><accDesc>${name}</accDesc><accTp>${type}</accTp>` +
        `${rgs ? `<RGScode>${rgs}</RGScode>` : ''}</ledgerAccount>`;
    const line = (nr: number, id: string, amount: string, side: 'D' | 'C') =>
        `<trLine><nr>${nr}</nr><accID>${id}</accID><docRef>1</docRef><effDate>2026-03-01</effDate>` +
        `<amnt>${amount}</amnt><amntTp>${side}</amntTp></trLine>`;
    const transaction = (nr: number, debit: string, credit: string, amount: string) =>
        `<transaction><nr>${nr}</nr><desc>Boeking</desc><periodNumber>1</periodNumber><trDt>2026-03-01</trDt>` +
        `${line(1, debit, amount, 'D')}${line(2, credit, amount, 'C')}</transaction>`;
    return (
        '<?xml version="1.0" encoding="UTF-8"?>' +
        '<auditfile xmlns="http://www.odb.belastingdienst.nl/Belastingdienst/BCPP/1.1/structures/XmlauditfileXAF_4.0">' +
        '<header><fiscalYear>2025-2026</fiscalYear><startDate>2025-09-01</startDate><endDate>2026-08-31</endDate>' +
        '<curCode>EUR</curCode><dateCreated>2026-09-10</dateCreated><softwareDesc>Ander pakket</softwareDesc>' +
        '<softwareVersion>1</softwareVersion><RGSVersion>3.9</RGSVersion></header>' +
        '<company><companyName>Studievereniging Proef</companyName><taxRegistrationCountry>NL</taxRegistrationCountry>' +
        '<taxRegIdent></taxRegIdent><generalLedger>' +
        account('1000', 'Kas', 'B', 'BLimKasKas') +
        account('1100', 'Bank', 'B', 'BLimBanRba') +
        account('0500', 'Algemene reserve', 'B', 'BEivOvrAlr') +
        account('8000', 'Contributie', 'P', 'WOvbSgbBvlBvl') +
        account('4210', 'Kosten Acie', 'P', 'WBedAlkOal') +
        account('4999', 'Diverse kosten', 'P') +
        '</generalLedger><periods><period><periodNumber>1</periodNumber><startDatePeriod>2025-09-01</startDatePeriod>' +
        '<endDatePeriod>2026-08-31</endDatePeriod></period></periods>' +
        '<openingBalance><linesCount>2</linesCount><totalDebit>1500.00</totalDebit><totalCredit>1500.00</totalCredit>' +
        '<obLine><nr>1</nr><accID>1100</accID><amnt>1500.00</amnt><amntTp>D</amntTp></obLine>' +
        '<obLine><nr>2</nr><accID>0500</accID><amnt>1500.00</amnt><amntTp>C</amntTp></obLine></openingBalance>' +
        '<transactions><linesCount>6</linesCount><totalDebit>650.00</totalDebit><totalCredit>650.00</totalCredit>' +
        '<journal><jrnID>M</jrnID><desc>Memoriaal</desc>' +
        transaction(1, '1100', '8000', '500.00') +
        transaction(2, '4210', '1100', '120.00') +
        transaction(3, '4999', '1100', '30.00') +
        '</journal></transactions></company></auditfile>'
    );
}

test('the penningmeester reads in the last year closed elsewhere and maps its accounts', async ({ page }, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);
    await page.goto('/beginbalans');

    await page.getByRole('button', { name: 'XAF inlezen' }).click();
    await page
        .getByLabel('XAF-bestand')
        .setInputFiles({ name: 'auditfile.xaf', mimeType: 'application/xml', buffer: Buffer.from(auditfile()) });
    await expectNoAxeViolations(page);
    await page.getByRole('dialog').getByRole('button', { name: 'Inlezen' }).click();

    await expect(page.getByRole('heading', { name: 'XAF 2025-2026 koppelen' })).toBeVisible();
    await expect(page.getByRole('combobox', { name: 'OpenCash-rekening (4210 Kosten Acie)' })).toHaveValue(/^4090 /);
    const code = page.getByRole('combobox', { name: 'RGS-code (4999 Diverse kosten)' });
    await code.fill('WBedAlkOal');
    await page.getByRole('option', { name: 'WBedAlkOal', exact: true }).click();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'beginbalans-xaf');
    await page.getByRole('button', { name: 'Koppeling bevestigen en boeken' }).click();

    await expect(page.getByRole('link', { name: /^Boeking \d{4}-0001$/ })).toBeVisible();
    await expect(page.getByRole('link', { name: 'Auditfile 2025-2026' })).toBeVisible();
    await expect(page.getByRole('cell', { name: '€ 1.850,00', exact: true })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'beginbalans-xaf-geboekt');
});
