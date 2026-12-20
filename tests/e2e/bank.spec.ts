// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, type Page, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { invoice } from './pdf';
import { screenshot, signInAsPenningmeester } from './session';

test.use({ viewport: { width: 1440, height: 900 } });

/** A synthetic Dutch IBAN with the non-existent bank code TEST and valid check digits. */
function iban(number: number) {
    const bban = `TEST${String(number).padStart(10, '0')}`;
    const digits = `${bban}NL00`.replace(/[A-Z]/g, (letter) => parseInt(letter, 36).toString());
    const remainder = digits.split('').reduce((rest, digit) => (rest * 10 + Number(digit)) % 97, 0);
    return `NL${String(98 - remainder).padStart(2, '0')}${bban}`;
}

/** A synthetic camt.053.001.02 day statement of `account` with two booked lines on `day`. */
function statement(account: string, day = '2026-10-01') {
    const entry = (cents: number, reference: string, party: string, name: string, number: number, text: string) =>
        `<Ntry><Amt Ccy="EUR">${(Math.abs(cents) / 100).toFixed(2)}</Amt><CdtDbtInd>${cents < 0 ? 'DBIT' : 'CRDT'}</CdtDbtInd>` +
        `<Sts>BOOK</Sts><BookgDt><Dt>${day}</Dt></BookgDt><ValDt><Dt>${day}</Dt></ValDt>` +
        `<AcctSvcrRef>${reference}</AcctSvcrRef><BkTxCd><Domn><Cd>PMNT</Cd><Fmly><Cd>RCDT</Cd><SubFmlyCd>ESCT</SubFmlyCd></Fmly></Domn></BkTxCd>` +
        `<NtryDtls><TxDtls><RltdPties><${party}><Nm>${name}</Nm></${party}><${party}Acct><Id><IBAN>${iban(number)}</IBAN></Id></${party}Acct></RltdPties>` +
        `<RmtInf><Ustrd>${text}</Ustrd></RmtInf></TxDtls></NtryDtls></Ntry>`;
    const balance = (code: string, cents: number, date: string) =>
        `<Bal><Tp><CdOrPrtry><Cd>${code}</Cd></CdOrPrtry></Tp><Amt Ccy="EUR">${(cents / 100).toFixed(2)}</Amt>` +
        `<CdtDbtInd>CRDT</CdtDbtInd><Dt><Dt>${date}</Dt></Dt></Bal>`;
    return (
        `<?xml version="1.0" encoding="UTF-8"?><Document xmlns="urn:iso:std:iso:20022:tech:xsd:camt.053.001.02"><BkToCstmrStmt>` +
        `<GrpHdr><MsgId>MSG-E2E</MsgId><CreDtTm>2026-10-02T06:00:00</CreDtTm></GrpHdr>` +
        `<Stmt><Id>STMT-E2E</Id><CreDtTm>2026-10-02T06:00:00</CreDtTm><Acct><Id><IBAN>${account}</IBAN></Id><Ccy>EUR</Ccy></Acct>` +
        balance('OPBD', 100000, day) +
        balance('CLBD', 108450, day) +
        entry(12500, 'E2E-0001', 'Dbtr', 'Synthetisch Lid', 2, 'Contributie 2026') +
        entry(-4050, 'E2E-0002', 'Cdtr', 'Synthetische Drukkerij', 3, 'Factuur 2026-017') +
        `</Stmt></BkToCstmrStmt></Document>`
    );
}

/**
 * Uploads `xml` as a statement on Te verwerken and waits for the import to answer, which can take
 * longer than an assertion's timeout on a loaded runner.
 */
async function uploadStatement(page: Page, xml: string) {
    await page.getByRole('button', { name: 'Afschrift uploaden' }).click();
    await page
        .getByLabel('Bestand')
        .setInputFiles({ name: 'afschrift.xml', mimeType: 'application/xml', buffer: Buffer.from(xml) });
    const imported = page.waitForResponse(
        (response) => response.request().method() === 'POST' && new URL(response.url()).pathname === '/te-verwerken',
    );
    await page.getByRole('dialog').getByRole('button', { name: 'Afschrift uploaden' }).click();
    await imported;
}

test('the penningmeester registers the bank account, uploads a statement and books a line', async ({
    page,
}, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);
    const account = iban(1);

    await page.goto('/settings/bankrekeningen');
    await expect(page.getByText('Nog geen bankrekeningen.')).toBeVisible();
    // The page holds bank accounts only; a kas is an account of the Rekeningschema.
    await expect(page.getByRole('link', { name: 'Bankrekeningen', exact: true })).toHaveAttribute(
        'aria-current',
        'page',
    );
    await page.getByRole('button', { name: 'Rekening toevoegen' }).click();
    const dialog = page.getByRole('dialog');
    await dialog.getByRole('combobox', { name: 'Grootboekrekening' }).fill('1100');
    await page.getByRole('option', { name: /1100/ }).click();
    await dialog.getByLabel('IBAN').fill(account);
    await dialog.getByRole('checkbox', { name: /op naam van de vereniging/ }).click();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'bankrekening-toevoegen');
    await dialog.getByRole('button', { name: 'Rekening toevoegen' }).click();
    await expect(page.getByText(account.match(/.{1,4}/g)?.join(' ') ?? account)).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'bankrekeningen');

    await page.getByRole('button', { name: /^Acties voor / }).click();
    await page.getByRole('menuitem', { name: 'Kostenplaats wijzigen' }).click();
    const change = page.getByRole('dialog', { name: /^Kostenplaats van / });
    await expect(change.getByRole('combobox', { name: 'Kostenplaats (optioneel)' })).toHaveValue('');
    await change.getByRole('combobox', { name: 'Kostenplaats (optioneel)' }).fill('100');
    await page.getByRole('option', { name: '100 Algemeen' }).click();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'bankrekening-kostenplaats');
    await change.getByRole('button', { name: 'Opslaan' }).click();
    await expect(change).toHaveCount(0);
    await expect(page.getByRole('row', { name: /100 Algemeen/ })).toBeVisible();
    await screenshot(page, testInfo, 'bankrekeningen-kostenplaats');
    await page.getByRole('button', { name: /^Acties voor / }).click();
    await page.getByRole('menuitem', { name: 'Kostenplaats wijzigen' }).click();
    await expect(change.getByRole('combobox', { name: 'Kostenplaats (optioneel)' })).toHaveValue('100 Algemeen');
    await change.getByRole('button', { name: 'Annuleren' }).click();
    await expect(change).toHaveCount(0);
    await expect(page.getByRole('button', { name: /^Acties voor / })).toBeFocused();

    await page.goto('/te-verwerken');
    await expect(page.getByRole('heading', { level: 1, name: 'Te verwerken' })).toBeVisible();
    await uploadStatement(page, statement(account));
    await expect(page.getByText('Synthetische Drukkerij')).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'te-verwerken');

    await page.getByRole('button', { name: /Synthetisch Lid/ }).click();
    await page.getByRole('menuitem', { name: 'Boeken' }).click();
    const book = page.getByRole('dialog');
    await book.getByRole('combobox', { name: 'Tegenrekening' }).fill('8000');
    await page.getByRole('option', { name: /8000/ }).click();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'te-verwerken-boeken');
    await book.getByRole('button', { name: 'Boeken' }).click();
    await expect(page.getByText('Synthetisch Lid')).toHaveCount(0);
    await expect(page.getByText('1 open regel')).toBeVisible();

    // A line on crediteuren names its relatie; an unknown IBAN offers its counterparty as a new one.
    await page.getByRole('button', { name: /Synthetische Drukkerij/ }).click();
    await page.getByRole('menuitem', { name: 'Boeken' }).click();
    await book.getByRole('combobox', { name: 'Tegenrekening' }).fill('1400');
    await page.getByRole('option', { name: /1400/ }).click();
    await book.getByRole('combobox', { name: 'Relatie' }).fill('Synthetische');
    await page.getByRole('option', { name: 'Nieuwe relatie: Synthetische Drukkerij' }).click();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'te-verwerken-nieuwe-relatie');
    await book.getByRole('button', { name: 'Boeken' }).click();
    await expect(page.getByText('Synthetische Drukkerij')).toHaveCount(0);
    await page.goto('/relaties');
    await expect(page.getByRole('link', { name: 'Synthetische Drukkerij' })).toBeVisible();
});

test('a typed receipt gets its bank line proposed and is linked with one booking', async ({ page }, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);
    const account = iban(1);

    await page.goto('/settings/bankrekeningen');
    await page.getByRole('button', { name: 'Rekening toevoegen' }).click();
    const register = page.getByRole('dialog');
    await register.getByRole('combobox', { name: 'Grootboekrekening' }).fill('1100');
    await page.getByRole('option', { name: /1100/ }).click();
    await register.getByLabel('IBAN').fill(account);
    await register.getByRole('checkbox', { name: /op naam van de vereniging/ }).click();
    await register.getByRole('button', { name: 'Rekening toevoegen' }).click();
    await expect(register).toBeHidden();

    await page.goto('/te-verwerken');
    await uploadStatement(page, statement(account));
    await expect(page.getByText('Synthetische Drukkerij')).toBeVisible();

    await page.goto('/documenten');
    await page.getByRole('button', { name: 'Uploaden' }).click();
    const upload = page.getByRole('dialog');
    await upload
        .getByLabel('Bestanden')
        .setInputFiles({ name: 'factuur-drukwerk.pdf', mimeType: 'application/pdf', buffer: invoice() });
    await upload.getByRole('textbox', { name: 'Bedrag' }).fill('40,50');
    await upload.getByLabel('Datum').fill('2026-10-01');
    await upload.getByLabel('Tegenpartij').fill('Synthetische Drukkerij');
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'document-uploaden-met-gegevens');
    await upload.getByRole('button', { name: 'Uploaden' }).click();
    await expect(page.getByText(/Voorstel: Synthetische Drukkerij/)).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'nog-te-koppelen-voorstel');

    await page.getByRole('button', { name: 'Acties voor factuur-drukwerk.pdf' }).click();
    await page.getByRole('menuitem', { name: 'Koppelen aan bankregel' }).click();
    const link = page.getByRole('dialog');
    await link.getByRole('combobox', { name: 'Tegenrekening' }).fill('4010');
    await page.getByRole('option', { name: /4010/ }).click();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'document-koppelen');
    await link.getByRole('button', { name: 'Koppelen' }).click();
    await expect(page.getByText('Alles is gekoppeld.')).toBeVisible();
});

test('a btw-plichtige vereniging books a bank line with its btw', async ({ page }, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);
    const account = iban(1);

    await page.getByRole('link', { name: 'Instellingen' }).click();
    await page.getByRole('link', { name: 'Btw en vpb' }).click();
    await page.getByRole('button', { name: 'Ingangsdatum' }).click();
    // Today lies in the test vereniging's first boekjaar, and the statement's lines are of today.
    await page.locator('[data-today]').getByRole('button').click();
    await page.getByRole('radio', { name: 'Btw-plichtig', exact: true }).click();
    await page.getByRole('button', { name: 'Status vastleggen' }).click();
    await expect(page.getByRole('cell', { name: 'Btw-plichtig', exact: true })).toBeVisible();

    await page.goto('/settings/bankrekeningen');
    await page.getByRole('button', { name: 'Rekening toevoegen' }).click();
    const register = page.getByRole('dialog');
    await register.getByRole('combobox', { name: 'Grootboekrekening' }).fill('1100');
    await page.getByRole('option', { name: /1100/ }).click();
    await register.getByLabel('IBAN').fill(account);
    await register.getByRole('checkbox', { name: /op naam van de vereniging/ }).click();
    await register.getByRole('button', { name: 'Rekening toevoegen' }).click();
    await expect(register).toBeHidden();

    const today = new Date().toLocaleDateString('sv-SE', { timeZone: 'Europe/Amsterdam' });
    await page.goto('/te-verwerken');
    await uploadStatement(page, statement(account, today));
    await expect(page.getByText('Synthetische Drukkerij')).toBeVisible();

    await page.getByRole('button', { name: /Synthetische Drukkerij/ }).click();
    await page.getByRole('menuitem', { name: 'Boeken' }).click();
    const book = page.getByRole('dialog');
    // A balans account takes no btw.
    await book.getByRole('combobox', { name: 'Tegenrekening' }).fill('1410');
    await page.getByRole('option', { name: /1410/ }).click();
    await expect(book.getByRole('combobox', { name: 'Btw' })).toHaveCount(0);
    await book.getByRole('combobox', { name: 'Tegenrekening' }).fill('4010');
    await page.getByRole('option', { name: /4010/ }).click();
    await book.getByRole('combobox', { name: 'Btw' }).click();
    await page.getByRole('option', { name: '21%' }).click();
    // 40,50 incl. 21% holds 7,03 btw; the invoice's 7,01 is two cents off and asks for a reason.
    const btwAmount = book.getByRole('textbox', { name: 'Btw-bedrag' });
    await expect(btwAmount).toHaveValue('7,03');
    await btwAmount.fill('7,01');
    await expect(book.getByText('Btw wijkt af van het tarief')).toBeVisible();
    await book.getByLabel('Reden voor het afwijkende btw-bedrag').fill('Zo op de factuur');
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'te-verwerken-btw');
    await book.getByRole('button', { name: 'Boeken' }).click();
    await expect(page.getByText('Synthetische Drukkerij')).toHaveCount(0);

    // Money in on a cost account is a credit note: its btw lowers the voorbelasting.
    await page.getByRole('button', { name: /Synthetisch Lid/ }).click();
    await page.getByRole('menuitem', { name: 'Boeken' }).click();
    await book.getByRole('combobox', { name: 'Tegenrekening' }).fill('4010');
    await page.getByRole('option', { name: /4010/ }).click();
    await book.getByRole('combobox', { name: 'Btw' }).click();
    await page.getByRole('option', { name: '21%' }).click();
    // 125,00 incl. 21% holds 21,69 btw.
    await expect(btwAmount).toHaveValue('21,69');
    await book.getByLabel('Omschrijving').fill('Creditnota drukwerk');
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'te-verwerken-creditnota');
    await book.getByRole('button', { name: 'Boeken' }).click();
    await expect(page.getByText('Synthetisch Lid')).toHaveCount(0);

    await page.goto('/boekingen');
    await page
        .getByRole('link', { name: /Boeking 2026-0001 openen/ })
        .first()
        .click();
    await expect(page.getByRole('rowheader', { name: /1610/ })).toBeVisible();
    await expect(page.getByRole('cell', { name: '€ 7,01' })).toBeVisible();
    await expect(page.getByText('Zo op de factuur')).toBeVisible();
});
