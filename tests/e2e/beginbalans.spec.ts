// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from './test';

import { expectNoAxeViolations } from './axe';
import { invoice } from './pdf';
import { clickThrough, screenshot, signInAsPenningmeester } from './session';

test('the penningmeester enters the beginbalans once and reads it back', async ({ page }, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);

    await page.getByRole('link', { name: 'Boekingen' }).click();
    await clickThrough(page.getByRole('link', { name: 'Beginbalans', exact: true }));
    await expect(page.getByRole('heading', { level: 1, name: /^Beginbalans / })).toBeVisible();
    await expectNoAxeViolations(page);

    // Boeken waits until debet and credit are equal.
    const book = page.getByRole('button', { name: 'Boeken' });
    // With nothing filled in there is no difference to show yet.
    await expect(book).toBeDisabled();
    await expect(page.getByText(/^Verschil /)).toHaveCount(0);
    await page.getByRole('textbox', { name: /Beginsaldo 1100 / }).fill('1.250,00');
    await page.getByRole('textbox', { name: /Beginsaldo 0500 / }).fill('1.000');
    await expect(page.getByText('Verschil € 250,00')).toBeVisible();
    await expect(book).toBeDisabled();
    await page.getByRole('textbox', { name: /Beginsaldo 0510 / }).fill('250');
    await expect(page.getByText('In balans')).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'beginbalans');
    await clickThrough(book);

    await expect(page.getByRole('link', { name: /^Boeking \d{4}-0001$/ })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Boeken' })).toHaveCount(0);
    await expect(page.getByRole('cell', { name: '€ 1.250,00', exact: true })).toBeVisible();
    await expectNoAxeViolations(page);

    // The signed balans of the year before goes with the opening entry.
    await page.getByRole('button', { name: 'Document toevoegen' }).click();
    await page
        .getByLabel('Nieuw bestand')
        .setInputFiles({ name: 'balans-vorig-jaar.pdf', mimeType: 'application/pdf', buffer: invoice('Balans 2025') });
    await clickThrough(page.getByRole('dialog').getByRole('button', { name: 'Document toevoegen' }));
    await expect(page.getByRole('img', { name: 'Voorbeeld van balans-vorig-jaar.pdf' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'beginbalans-geboekt');
});

type Side = 'D' | 'C';

/** Writes euro cents as an XAF decimal, 1850.00 for 185000. */
const euros = (cents: number) => `${Math.trunc(cents / 100)}.${String(cents % 100).padStart(2, '0')}`;

/** A transaction of a synthetic XAF: one debit and one credit line, with an optional kostenplaats code. */
interface Booking {
    nr: number;
    on: string;
    debit: string;
    credit: string;
    /** Euro cents. */
    amount: number;
    cost?: string;
}

/** Builds a synthetic XAF 4.0 file of one boekjaar: a fixed chart, the opening balance and the transactions. */
function auditfile(
    year: { label: string; start: string; end: string; created: string },
    opening: [string, number, Side][],
    bookings: Booking[],
) {
    const account = (id: string, name: string, type: 'B' | 'P', rgs?: string) =>
        `<ledgerAccount><accID>${id}</accID><accDesc>${name}</accDesc><accTp>${type}</accTp>` +
        `${rgs ? `<RGScode>${rgs}</RGScode>` : ''}</ledgerAccount>`;
    const line = (nr: number, id: string, booking: Booking, side: Side) =>
        `<trLine><nr>${nr}</nr><accID>${id}</accID><docRef>1</docRef><effDate>${booking.on}</effDate>` +
        `<amnt>${euros(booking.amount)}</amnt><amntTp>${side}</amntTp>` +
        `${booking.cost && side === 'C' ? `<cost>${booking.cost}</cost>` : ''}</trLine>`;
    const transaction = (booking: Booking) =>
        `<transaction><nr>${booking.nr}</nr><desc>Boeking ${booking.nr}</desc><periodNumber>1</periodNumber>` +
        `<trDt>${booking.on}</trDt>${line(1, booking.debit, booking, 'D')}${line(2, booking.credit, booking, 'C')}</transaction>`;
    const debit = euros(opening.reduce((sum, [, cents, side]) => (side === 'D' ? sum + cents : sum), 0));
    const moved = euros(bookings.reduce((sum, booking) => sum + booking.amount, 0));
    return (
        '<?xml version="1.0" encoding="UTF-8"?>' +
        '<auditfile xmlns="http://www.odb.belastingdienst.nl/Belastingdienst/BCPP/1.1/structures/XmlauditfileXAF_4.0">' +
        `<header><fiscalYear>${year.label}</fiscalYear><startDate>${year.start}</startDate><endDate>${year.end}</endDate>` +
        `<curCode>EUR</curCode><dateCreated>${year.created}</dateCreated><softwareDesc>Ander pakket</softwareDesc>` +
        '<softwareVersion>1</softwareVersion><RGSVersion>3.9</RGSVersion></header>' +
        '<company><companyName>Studievereniging Proef</companyName><taxRegistrationCountry>NL</taxRegistrationCountry>' +
        '<taxRegIdent></taxRegIdent><generalLedger>' +
        account('1000', 'Kas', 'B', 'BLimKasKas') +
        account('1100', 'Bank', 'B', 'BLimBanRba') +
        account('0500', 'Algemene reserve', 'B', 'BEivOvrAlr') +
        account('8000', 'Contributie', 'P', 'WOvbSgbBvlBvl') +
        account('4210', 'Kosten Acie', 'P', 'WBedAlkOal') +
        account('4999', 'Diverse kosten', 'P') +
        `</generalLedger><periods><period><periodNumber>1</periodNumber><startDatePeriod>${year.start}</startDatePeriod>` +
        `<endDatePeriod>${year.end}</endDatePeriod></period></periods>` +
        `<openingBalance><linesCount>${opening.length}</linesCount><totalDebit>${debit}</totalDebit><totalCredit>${debit}</totalCredit>` +
        opening
            .map(
                ([id, amount, side], at) =>
                    `<obLine><nr>${at + 1}</nr><accID>${id}</accID><amnt>${euros(amount)}</amnt><amntTp>${side}</amntTp></obLine>`,
            )
            .join('') +
        '</openingBalance>' +
        `<transactions><linesCount>${bookings.length * 2}</linesCount><totalDebit>${moved}</totalDebit><totalCredit>${moved}</totalCredit>` +
        '<journal><jrnID>M</jrnID><desc>Memoriaal</desc>' +
        bookings.map(transaction).join('') +
        '</journal></transactions></company></auditfile>'
    );
}

/** A synthetic XAF 4.0 file of boekjaar 2025-2026, the year before the vereniging's first boekjaar in OpenCash. */
function xafClosed() {
    const on = '2026-03-01';
    return auditfile(
        { label: '2025-2026', start: '2025-09-01', end: '2026-08-31', created: '2026-09-10' },
        [
            ['1100', 150_000, 'D'],
            ['0500', 150_000, 'C'],
        ],
        [
            { nr: 1, on, debit: '1100', credit: '8000', amount: 50_000 },
            { nr: 2, on, debit: '4210', credit: '1100', amount: 12_000 },
            { nr: 3, on, debit: '4999', credit: '1100', amount: 3_000 },
        ],
    );
}

/**
 * A synthetic XAF 4.0 file of boekjaar 2026-2027 up to the switch on 2026-12-01: it opens with the
 * closing balance of {@link xafClosed}, its result in the reserve.
 */
function xafCurrent() {
    return auditfile(
        { label: '2026-2027', start: '2026-09-01', end: '2027-08-31', created: '2026-12-01' },
        [
            ['1100', 185_000, 'D'],
            ['0500', 185_000, 'C'],
        ],
        [
            { nr: 1, on: '2026-10-03', debit: '1100', credit: '8000', amount: 24_000, cost: '210' },
            { nr: 2, on: '2026-11-12', debit: '4210', credit: '1100', amount: 6_000 },
        ],
    );
}

test('the penningmeester reads in the last year closed elsewhere and maps its accounts', async ({ page }, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);
    await page.goto('/beginbalans');
    await expect(page.getByRole('alert').filter({ hasText: 'Overstappen van een ander pakket?' })).toBeVisible();
    await screenshot(page, testInfo, 'beginbalans-overstap');

    await page.getByRole('button', { name: 'XAF inlezen' }).click();
    await page
        .getByLabel('XAF van het laatst afgesloten boekjaar')
        .setInputFiles({ name: 'auditfile.xaf', mimeType: 'application/xml', buffer: Buffer.from(xafClosed()) });
    await expectNoAxeViolations(page);
    await clickThrough(page.getByRole('dialog').getByRole('button', { name: 'Inlezen' }));

    await expect(page.getByRole('heading', { name: 'XAF 2025-2026 koppelen' })).toBeVisible();
    await expect(page.getByRole('combobox', { name: 'OpenCash-rekening (4210 Kosten Acie)' })).toHaveValue(/^4090 /);
    const code = page.getByRole('combobox', { name: 'RGS-code (4999 Diverse kosten)' });
    await code.fill('WBedAlkOal');
    await page.getByRole('option', { name: 'Algemene kosten WBedAlkOal', exact: true }).click();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'beginbalans-xaf');
    await clickThrough(page.getByRole('button', { name: 'Koppeling bevestigen en boeken' }));

    await expect(page.getByRole('link', { name: /^Boeking \d{4}-0001$/ })).toBeVisible();
    await expect(page.getByRole('link', { name: 'Auditfile 2025-2026' })).toBeVisible();
    await expect(page.getByRole('cell', { name: '€ 1.850,00', exact: true })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'beginbalans-xaf-geboekt');
});

test('the penningmeester switches to OpenCash in the middle of the boekjaar', async ({ page }, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);
    await page.goto('/beginbalans');

    await page.getByRole('button', { name: 'XAF inlezen' }).click();
    await page
        .getByLabel('XAF van dit boekjaar tot de overstap')
        .setInputFiles({ name: 'lopend.xaf', mimeType: 'application/xml', buffer: Buffer.from(xafCurrent()) });
    await page.getByLabel('Eerste dag in OpenCash').fill('2026-12-01');
    await page
        .getByLabel('XAF van het laatst afgesloten boekjaar')
        .setInputFiles({ name: 'afgesloten.xaf', mimeType: 'application/xml', buffer: Buffer.from(xafClosed()) });
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'beginbalans-xaf-overstap-inlezen');
    await clickThrough(page.getByRole('dialog').getByRole('button', { name: 'Inlezen' }));

    await expect(page.getByRole('heading', { name: 'XAF 2025-2026 + 2026-2027 koppelen' })).toBeVisible();
    await expect(page.getByText(/OpenCash boekt vanaf 1 dec 2026/)).toBeVisible();
    await expect(page.getByRole('combobox', { name: 'Koppeling voor Kostenplaats 210' })).toBeVisible();
    const code = page.getByRole('combobox', { name: 'RGS-code (4999 Diverse kosten)' });
    await code.fill('WBedAlkOal');
    await page.getByRole('option', { name: 'Algemene kosten WBedAlkOal', exact: true }).click();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'beginbalans-xaf-overstap');
    await clickThrough(page.getByRole('button', { name: 'Koppeling bevestigen en boeken' }));

    await expect(page.getByRole('link', { name: /^Boeking \d{4}-0001$/ })).toBeVisible();
    await expect(page.getByRole('link', { name: 'Auditfile 2025-2026' })).toBeVisible();
    await expect(page.getByRole('link', { name: 'Auditfile 2026-2027' })).toBeVisible();
    await expectNoAxeViolations(page);

    // The history shows in the grootboek beside the bookings in OpenCash, without a link.
    await page.getByRole('link', { name: 'Grootboek', exact: true }).click();
    await clickThrough(page.getByRole('link', { name: 'Rekening 1100 Bank openen' }));
    await expect(page.getByText('XAF 1', { exact: true }).first()).toBeVisible();
    await expect(page.getByRole('link', { name: /XAF 1/ })).toHaveCount(0);
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'rapporten-rekening-xaf');
});

test('a tijdvak filed before the switch shows as filed elsewhere', async ({ page }, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);
    await page.getByRole('link', { name: 'Instellingen' }).click();
    await page.getByRole('link', { name: 'Btw en vpb' }).click();
    await page.getByRole('button', { name: 'Wijzigen' }).click();
    await page.getByRole('button', { name: 'Ingangsdatum' }).click();
    // Btw-plichtig from the first day of the boekjaar, so the tijdvak before the switch never depends on today.
    const firstDay = page.locator('[data-day="2026-09-01"]');
    while (!(await firstDay.isVisible())) await page.locator('.rdp-button_previous').click();
    await firstDay.getByRole('button').click();
    await page.getByRole('radio', { name: 'Btw-plichtig', exact: true }).click();
    await clickThrough(page.getByRole('button', { name: 'Status vastleggen' }));
    await expect(page.getByRole('dialog', { name: 'Btw-status' })).toBeHidden();
    await expect(page.getByText('Btw-plichtig', { exact: true })).toBeVisible();

    await page.goto('/beginbalans');
    await page.getByRole('button', { name: 'XAF inlezen' }).click();
    await page
        .getByLabel('XAF van dit boekjaar tot de overstap')
        .setInputFiles({ name: 'lopend.xaf', mimeType: 'application/xml', buffer: Buffer.from(xafCurrent()) });
    await page.getByLabel('Eerste dag in OpenCash').fill('2026-12-01');
    await clickThrough(page.getByRole('dialog').getByRole('button', { name: 'Inlezen' }));

    await expect(page.getByRole('heading', { level: 3, name: 'Btw-aangiften in het vorige pakket' })).toBeVisible();
    await expect(page.getByLabel(/^Ingediend op \(/)).toHaveValue('');
    const code = page.getByRole('combobox', { name: 'RGS-code (4999 Diverse kosten)' });
    await code.fill('WBedAlkOal');
    await page.getByRole('option', { name: 'Algemene kosten WBedAlkOal', exact: true }).click();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'beginbalans-xaf-aangiften');
    await clickThrough(page.getByRole('button', { name: 'Koppeling bevestigen en boeken' }));
    await expect(page.getByRole('link', { name: /^Boeking \d{4}-0001$/ })).toBeVisible();

    // The quarter before the switch shows its mark beside its figures.
    await page.goto('/rapporten/btw?tijdvak=2026-09-01');
    await expect(page.getByText('Elders ingediend, datum onbekend')).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'btw-elders-ingediend');
});
