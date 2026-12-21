// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { deflateSync } from 'node:zlib';

import { type Browser, expect, type Page, test, type TestInfo } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { answered, clickThrough, authenticator, screenshot, seedCast } from './session';

test.use({ viewport: { width: 1440, height: 900 } });

/** A synthetic Dutch IBAN with the non-existent bank code TEST and valid check digits. */
/** A synthetic Dutch IBAN at the bank `code`; an account number below ten fails the elfproef, so no real account has it. */
function iban(number: number, code = 'TEST') {
    const bban = `${code}${String(number).padStart(10, '0')}`;
    const digits = Array.from(`${bban}NL00`, (c) => parseInt(c, 36).toString()).join('');
    const remainder = Array.from(digits, Number).reduce((rest, digit) => (rest * 10 + digit) % 97, 0);
    return `NL${String(98 - remainder).padStart(2, '0')}${bban}`;
}

/** A small synthetic photo of a receipt: a grey PNG. */
function receipt() {
    const crc = (bytes: Buffer) => {
        let c = ~0;
        for (const byte of bytes) {
            c ^= byte;
            for (let k = 0; k < 8; k++) c = (c >>> 1) ^ (0xedb88320 & -(c & 1));
        }
        return ~c >>> 0;
    };
    const chunk = (type: string, data: Buffer) => {
        const body = Buffer.concat([Buffer.from(type), data]);
        const length = Buffer.alloc(4);
        length.writeUInt32BE(data.length);
        const sum = Buffer.alloc(4);
        sum.writeUInt32BE(crc(body));
        return Buffer.concat([length, body, sum]);
    };
    const [width, height] = [120, 180];
    const header = Buffer.alloc(13);
    header.writeUInt32BE(width, 0);
    header.writeUInt32BE(height, 4);
    header.writeUInt8(8, 8);
    header.writeUInt8(0, 9);
    const rows = Buffer.alloc((width + 1) * height, 200);
    for (let y = 0; y < height; y++) rows[y * (width + 1)] = 0;
    return Buffer.concat([
        Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
        chunk('IHDR', header),
        chunk('IDAT', deflateSync(rows)),
        chunk('IEND', Buffer.alloc(0)),
    ]);
}

/** Signs in through an invitation link in a new browser context of the project's colour scheme. */
async function signedIn(browser: Browser, testInfo: TestInfo, link: string): Promise<Page> {
    const context = await browser.newContext({
        colorScheme: testInfo.project.name === 'dark' ? 'dark' : 'light',
        viewport: { width: 1440, height: 900 },
    });
    const page = await context.newPage();
    await authenticator(page, { transport: 'internal' });
    await page.goto(link);
    await page.getByRole('button', { name: 'Passkey aanmaken' }).click();
    const downloading = page.waitForEvent('download');
    await page.getByRole('button', { name: 'Downloaden' }).click();
    await downloading;
    await clickThrough(page, page.getByRole('button', { name: 'Verder naar OpenCash' }));
    await expect(page.getByRole('heading', { level: 1, name: 'Overzicht' })).toBeVisible();
    return page;
}

test('a member hands in a declaratie and the penningmeester approves and books it', async ({ browser }, testInfo) => {
    test.setTimeout(240_000);
    const { invitations } = seedCast();
    const link = (role: string) => invitations.find((invitation) => invitation.role === role)?.link ?? '';

    const lid = await signedIn(browser, testInfo, link('lid'));
    await expect(lid.getByText('Mijn declaraties')).toBeVisible();
    await clickThrough(lid, lid.getByRole('link', { name: 'Declaraties', exact: true }));
    await expect(lid.getByRole('heading', { level: 1, name: 'Declaraties' })).toBeVisible();
    await expect(lid.getByText('Nog geen declaraties.')).toBeVisible();
    await expectNoAxeViolations(lid);
    await screenshot(lid, testInfo, 'declaraties-leeg');

    await lid.getByRole('button', { name: 'Nieuwe declaratie' }).click();
    const dialog = lid.getByRole('dialog');
    await dialog.getByLabel('Bon').setInputFiles({ name: 'bon.png', mimeType: 'image/png', buffer: receipt() });
    await dialog.getByLabel('Datum van de uitgave').fill('2026-10-05');
    await dialog.getByRole('textbox', { name: /Bedrag/ }).fill('34,95');
    await dialog.getByLabel('Omschrijving').fill('Boodschappen borrel');
    await dialog.getByLabel('IBAN').fill(iban(7));
    await dialog.getByLabel('Naam rekeninghouder').fill('Synthetisch Lid');
    // 5 October lies more than the default 60 days back, so the form asks why it comes late.
    await expect(dialog.getByText('Te laat ingediend')).toBeVisible();
    await dialog.getByLabel('Reden van te laat indienen').fill('Bon pas later gevonden');
    await expectNoAxeViolations(lid);
    const submitted = answered(lid, /^\/declaraties\/\d+$/);
    await dialog.getByRole('button', { name: 'Indienen' }).click();
    await submitted;

    await expect(lid.getByRole('heading', { level: 1, name: /^Declaratie \d+$/ })).toBeVisible();
    await expect(lid.getByText('Ingediend').first()).toBeVisible();
    await expect(lid.getByRole('img', { name: 'Bon: Boodschappen borrel, pagina 1' })).toBeVisible();
    await expect(lid.getByText(iban(7))).toHaveCount(0);
    await expectNoAxeViolations(lid);
    await screenshot(lid, testInfo, 'declaratie-ingediend');
    await lid.context().close();

    const pen = await signedIn(browser, testInfo, link('penningmeester'));
    await clickThrough(pen, pen.getByRole('link', { name: /^Beoordelen/ }));
    await expect(pen.getByRole('heading', { level: 1, name: 'Beoordelen' })).toBeVisible();
    await expect(pen.getByText('Nieuw IBAN')).toBeVisible();
    await expect(pen.getByText('Te laat ingediend')).toBeVisible();
    await expectNoAxeViolations(pen);
    await screenshot(pen, testInfo, 'declaraties-beoordelen');

    // A begroting of 30,00 lasten on Algemeen, which this declaratie of 34,95 passes.
    await pen.goto('/settings/begroting');
    await pen.getByRole('button', { name: 'Nieuwe versie' }).click();
    await pen.getByRole('dialog').getByRole('button', { name: 'Opslaan' }).click();
    await pen.getByLabel('Begrote lasten Algemeen').fill('30');
    const saved = pen.waitForResponse((response) => response.url().includes('/settings/begroting'));
    await pen.getByRole('button', { name: 'Opslaan' }).first().click();
    await saved;
    await pen.goto('/settings/declaraties');
    await expect(pen.getByLabel('Termijn voor indienen')).toHaveValue('60');
    await expectNoAxeViolations(pen);
    await screenshot(pen, testInfo, 'settings-declaraties');

    await pen.goto('/declaraties/beoordelen');

    await clickThrough(pen, pen.getByRole('link', { name: 'Goedkeuren en boeken' }));
    await expect(pen.getByRole('heading', { level: 1, name: /^Declaratie \d+$/ })).toBeVisible();
    await expect(pen.getByText(iban(7).slice(0, 4)).first()).toBeVisible();
    await expectNoAxeViolations(pen);
    await screenshot(pen, testInfo, 'declaratie-beoordelen');

    await pen.getByRole('button', { name: 'Goedkeuren' }).click();
    const approve = pen.getByRole('dialog');
    await approve.getByRole('combobox', { name: /Categorie/ }).fill('4010');
    await pen.getByRole('option', { name: /4010/ }).click();
    await approve.getByRole('combobox', { name: 'Kostenplaats' }).click();
    await pen.getByRole('option', { name: /Algemeen/ }).click();
    await expect(approve.getByText('100 Algemeen gaat met deze boeking over budget.')).toBeVisible();
    await expectNoAxeViolations(pen);
    await screenshot(pen, testInfo, 'declaratie-budget');
    const approved = answered(pen, /^\/declaraties\/\d+$/);
    await approve.getByRole('button', { name: 'Goedkeuren en boeken' }).click();
    await approved;

    await expect(pen.getByText('Goedgekeurd').first()).toBeVisible();
    await expect(pen.getByRole('cell', { name: /4010/ })).toBeVisible();
    await expectNoAxeViolations(pen);
    await screenshot(pen, testInfo, 'declaratie-goedgekeurd');

    await clickThrough(pen, pen.getByRole('link', { name: 'Alle declaraties' }));
    await expect(pen.getByRole('heading', { level: 1, name: 'Alle declaraties' })).toBeVisible();
    await expect(pen.getByRole('link', { name: 'Declaratie Boodschappen borrel openen' })).toBeVisible();
    await expectNoAxeViolations(pen);
    await screenshot(pen, testInfo, 'declaraties-alle');
    await pen.getByRole('combobox', { name: 'Status' }).click();
    await clickThrough(pen, pen.getByRole('option', { name: 'Afgewezen' }));
    await expect(pen.getByText('Geen declaraties in dit boekjaar.')).toBeVisible();
    await expectNoAxeViolations(pen);

    // Paying it with a SEPA payment file, from an ABN AMRO account of the vereniging.
    await pen.goto('/settings/bankrekeningen');
    await pen.getByRole('button', { name: 'Rekening toevoegen' }).click();
    const register = pen.getByRole('dialog');
    await register.getByRole('combobox', { name: 'Grootboekrekening' }).fill('1100');
    await pen.getByRole('option', { name: /1100/ }).click();
    await register.getByLabel('IBAN').fill(iban(1, 'ABNA'));
    await register.getByRole('checkbox', { name: /op naam van de vereniging/ }).click();
    await clickThrough(pen, register.getByRole('button', { name: 'Rekening toevoegen' }));
    await expect(register).toHaveCount(0);

    await clickThrough(pen, pen.getByRole('link', { name: 'Uitbetalen' }));
    await expect(pen.getByRole('heading', { level: 1, name: 'Uitbetalen' })).toBeVisible();
    await expect(pen.getByRole('button', { name: 'SEPA-bestand', exact: true })).toHaveAttribute(
        'aria-pressed',
        'true',
    );
    await pen.getByRole('button', { name: 'Zelf betalen', exact: true }).click();
    await expect(pen.getByRole('checkbox', { name: 'Boodschappen borrel kiezen' })).toHaveCount(0);
    await expectNoAxeViolations(pen);
    await screenshot(pen, testInfo, 'declaraties-zelf-betalen');
    await pen.getByRole('button', { name: 'SEPA-bestand', exact: true }).click();
    await pen.getByRole('checkbox', { name: 'Boodschappen borrel kiezen' }).click();
    await expect(pen.getByText(/^1 gekozen, €\s34,95$/)).toBeVisible();
    await expectNoAxeViolations(pen);
    await screenshot(pen, testInfo, 'declaraties-uitbetalen');
    const downloading = pen.waitForEvent('download');
    await clickThrough(pen, pen.getByRole('button', { name: 'SEPA-bestand downloaden' }));
    const file = await downloading;
    expect(file.suggestedFilename()).toMatch(/^OPENCASH-\d+-\d+\.xml$/);
    await expect(
        pen.getByRole('button', { name: 'Boodschappen borrel vrijgeven uit het betaalbestand' }),
    ).toBeVisible();
    await expectNoAxeViolations(pen);
    await screenshot(pen, testInfo, 'declaraties-betaalbestand');
    await clickThrough(pen, pen.getByRole('button', { name: 'Boodschappen borrel vrijgeven uit het betaalbestand' }));
    await expect(pen.getByRole('checkbox', { name: 'Boodschappen borrel kiezen' })).toBeVisible();

    await pen.getByRole('button', { name: /Sam Proef/ }).click();
    await pen.getByRole('menuitem', { name: 'Taal' }).click();
    await clickThrough(pen, pen.getByRole('menuitemradio', { name: 'English' }));
    await expect(pen.locator('html')).toHaveAttribute('lang', 'en');
    await expect(pen.getByRole('heading', { level: 1, name: 'Pay out' })).toBeVisible();
    await pen.getByRole('checkbox', { name: 'Choose Boodschappen borrel' }).click();
    await expect(pen.getByRole('button', { name: 'Download SEPA file' })).toBeEnabled();
    await expectNoAxeViolations(pen);
    await screenshot(pen, testInfo, 'declaraties-uitbetalen-en');
    await pen.context().close();
});
