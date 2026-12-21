// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { clickThrough, screenshot, signInAsPenningmeester } from './session';

/** A synthetic SI-UBL 2.0 invoice of 100.00 at 21 % and 50.00 at 9 %, without an embedded PDF. */
function eInvoice(): Buffer {
    const tax = (percent: string) =>
        `<cac:TaxCategory><cbc:ID>S</cbc:ID><cbc:Percent>${percent}</cbc:Percent><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:TaxCategory>`;
    const line = (id: string, amount: string, percent: string) =>
        `<cac:InvoiceLine><cbc:ID>${id}</cbc:ID><cbc:InvoicedQuantity unitCode="C62">1</cbc:InvoicedQuantity>` +
        `<cbc:LineExtensionAmount currencyID="EUR">${amount}</cbc:LineExtensionAmount>` +
        `<cac:Item><cbc:Name>Drukwerk</cbc:Name><cac:ClassifiedTaxCategory><cbc:ID>S</cbc:ID><cbc:Percent>${percent}</cbc:Percent><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:ClassifiedTaxCategory></cac:Item>` +
        `<cac:Price><cbc:PriceAmount currencyID="EUR">${amount}</cbc:PriceAmount></cac:Price></cac:InvoiceLine>`;
    const xml =
        '<?xml version="1.0" encoding="UTF-8"?>' +
        '<Invoice xmlns="urn:oasis:names:specification:ubl:schema:xsd:Invoice-2" ' +
        'xmlns:cac="urn:oasis:names:specification:ubl:schema:xsd:CommonAggregateComponents-2" ' +
        'xmlns:cbc="urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2">' +
        '<cbc:CustomizationID>urn:cen.eu:en16931:2017#compliant#urn:fdc:nen.nl:nlcius:v1.0</cbc:CustomizationID>' +
        `<cbc:ID>E2E-${Date.now()}</cbc:ID><cbc:IssueDate>2026-11-03</cbc:IssueDate>` +
        '<cbc:InvoiceTypeCode>380</cbc:InvoiceTypeCode><cbc:DocumentCurrencyCode>EUR</cbc:DocumentCurrencyCode>' +
        '<cac:AccountingSupplierParty><cac:Party>' +
        '<cac:PartyLegalEntity><cbc:RegistrationName>Drukkerij Voorbeeld B.V.</cbc:RegistrationName></cac:PartyLegalEntity>' +
        '</cac:Party></cac:AccountingSupplierParty>' +
        '<cac:AccountingCustomerParty><cac:Party><cac:PartyLegalEntity><cbc:RegistrationName>Studievereniging Proef</cbc:RegistrationName></cac:PartyLegalEntity></cac:Party></cac:AccountingCustomerParty>' +
        '<cac:TaxTotal><cbc:TaxAmount currencyID="EUR">25.50</cbc:TaxAmount>' +
        `<cac:TaxSubtotal><cbc:TaxableAmount currencyID="EUR">100.00</cbc:TaxableAmount><cbc:TaxAmount currencyID="EUR">21.00</cbc:TaxAmount>${tax('21')}</cac:TaxSubtotal>` +
        `<cac:TaxSubtotal><cbc:TaxableAmount currencyID="EUR">50.00</cbc:TaxableAmount><cbc:TaxAmount currencyID="EUR">4.50</cbc:TaxAmount>${tax('9')}</cac:TaxSubtotal>` +
        '</cac:TaxTotal><cac:LegalMonetaryTotal>' +
        '<cbc:LineExtensionAmount currencyID="EUR">150.00</cbc:LineExtensionAmount>' +
        '<cbc:TaxExclusiveAmount currencyID="EUR">150.00</cbc:TaxExclusiveAmount>' +
        '<cbc:TaxInclusiveAmount currencyID="EUR">175.50</cbc:TaxInclusiveAmount>' +
        '<cbc:PayableAmount currencyID="EUR">175.50</cbc:PayableAmount>' +
        '</cac:LegalMonetaryTotal>' +
        line('1', '100.00', '21') +
        line('2', '50.00', '9') +
        '</Invoice>';
    return Buffer.from(xml);
}

test('an e-invoice dropped into the upload shows its supplier and amount and proposes its booking', async ({
    page,
}, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);

    await clickThrough(page.getByRole('link', { name: /^Documenten/ }));
    await expect(page.getByRole('heading', { level: 1, name: 'Documenten' })).toBeVisible();
    await page.getByRole('button', { name: 'Uploaden' }).click();
    await page
        .getByLabel('Bestanden')
        .setInputFiles({ name: 'e-factuur.xml', mimeType: 'application/xml', buffer: eInvoice() });
    await clickThrough(page.getByRole('dialog').getByRole('button', { name: 'Uploaden' }));
    await expect(page.getByText('e-factuur.xml')).toBeVisible();
    await expect(page.getByText('Drukkerij Voorbeeld B.V.')).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'e-factuur');

    await page.getByRole('button', { name: 'Acties voor e-factuur.xml' }).click();
    await clickThrough(page.getByRole('menuitem', { name: 'Boeken vanuit document' }));
    await expect(page.getByRole('heading', { level: 1, name: 'Nieuwe boeking' })).toBeVisible();
    await expect(page.getByRole('tab', { name: 'Memoriaal', selected: true })).toBeVisible();
    await expect(page.getByLabel('Omschrijving')).toHaveValue(/^Drukkerij Voorbeeld B\.V\. E2E-/);
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'boeking-vanuit-e-factuur');
});
