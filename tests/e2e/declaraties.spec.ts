// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { type Browser, expect, type Page, test, type TestInfo } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { answered, authenticator, clickThrough, screenshot, seedCast } from './session';

test.use({ viewport: { width: 1440, height: 900 } });

/** A synthetic Dutch IBAN with the non-existent bank code TEST and valid check digits. */
/** A synthetic Dutch IBAN at the bank `code`; an account number below ten fails the elfproef, so no real account has it. */
function iban(number: number, code = 'TEST') {
    const bban = `${code}${String(number).padStart(10, '0')}`;
    const digits = Array.from(`${bban}NL00`, (c) => parseInt(c, 36).toString()).join('');
    const remainder = Array.from(digits, Number).reduce((rest, digit) => (rest * 10 + digit) % 97, 0);
    return `NL${String(98 - remainder).padStart(2, '0')}${bban}`;
}

/** The synthetic receipt `name` of the fixture pages as a PNG, drawn by the browser. */
async function fixtureReceipt(page: Page, name: string) {
    const encoded = await page.evaluate(async (source) => {
        const image = new Image();
        image.src = source;
        await image.decode();
        const canvas = document.createElement('canvas');
        canvas.width = image.naturalWidth * 2;
        canvas.height = image.naturalHeight * 2;
        canvas.getContext('2d')?.drawImage(image, 0, 0, canvas.width, canvas.height);
        return canvas.toDataURL('image/png').split(',')[1] ?? '';
    }, `/_fixtures/bon/${name}`);
    return Buffer.from(encoded, 'base64');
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
    await clickThrough(page.getByRole('button', { name: 'Verder naar OpenCash' }));
    await expect(page.getByRole('heading', { level: 1, name: 'Overzicht' })).toBeVisible();
    return page;
}

test('a member hands in a declaratie and the penningmeester approves and books it', async ({ browser }, testInfo) => {
    test.setTimeout(240_000);
    const { invitations } = seedCast();
    const link = (role: string) => invitations.find((invitation) => invitation.role === role)?.link ?? '';

    const lid = await signedIn(browser, testInfo, link('lid'));
    await expect(lid.getByText('Mijn declaraties')).toBeVisible();
    await clickThrough(lid.getByRole('link', { name: 'Declaraties', exact: true }));
    await expect(lid.getByRole('heading', { level: 1, name: 'Declaraties' })).toBeVisible();
    await expect(lid.getByText('Nog geen declaraties.')).toBeVisible();
    await expectNoAxeViolations(lid);
    await screenshot(lid, testInfo, 'declaraties-leeg');

    await lid.getByRole('button', { name: 'Nieuwe declaratie' }).click();
    const dialog = lid.getByRole('dialog');
    await dialog
        .getByLabel('Bon')
        .setInputFiles({ name: 'bon.png', mimeType: 'image/png', buffer: await fixtureReceipt(lid, 'supermarkt') });
    await dialog.getByLabel('Datum van de uitgave').fill('2026-10-05');
    await dialog.getByRole('textbox', { name: /Bedrag/ }).fill('34,95');
    await dialog.getByLabel('Omschrijving').fill('Boodschappen borrel');
    await dialog.getByLabel('IBAN').fill(iban(7));
    await dialog.getByLabel('Naam rekeninghouder').fill('Synthetisch Lid');
    // 5 October lies more than the default 60 days back, so the form asks why it comes late.
    await expect(dialog.getByText('Te laat ingediend')).toBeVisible();
    await dialog.getByLabel('Reden van te laat indienen').fill('Bon pas later gevonden');
    await expectNoAxeViolations(lid);
    await clickThrough(dialog.getByRole('button', { name: 'Indienen' }));

    await expect(lid.getByRole('heading', { level: 1, name: /^Declaratie \d+$/ })).toBeVisible();
    await expect(lid.getByText('Ingediend').first()).toBeVisible();
    await expect(lid.getByRole('img', { name: 'Bon: Boodschappen borrel, pagina 1' })).toBeVisible();
    await expect(lid.getByText(iban(7))).toHaveCount(0);
    await expectNoAxeViolations(lid);
    await screenshot(lid, testInfo, 'declaratie-ingediend');

    // A second one, which the penningmeester rejects.
    await lid.goto('/declaraties');
    await lid.getByRole('button', { name: 'Nieuwe declaratie' }).click();
    const second = lid.getByRole('dialog');
    await second
        .getByLabel('Bon')
        .setInputFiles({ name: 'taxi.png', mimeType: 'image/png', buffer: await fixtureReceipt(lid, 'papierhandel') });
    await second.getByLabel('Datum van de uitgave').fill('2026-10-05');
    await second.getByRole('textbox', { name: /Bedrag/ }).fill('45');
    await second.getByLabel('Omschrijving').fill('Taxi na feest');
    await second.getByRole('checkbox', { name: /opnieuw gebruiken/ }).click();
    await second.getByLabel('Reden van te laat indienen').fill('Bon pas later gevonden');
    await clickThrough(second.getByRole('button', { name: 'Indienen' }));
    await expect(lid.getByRole('heading', { level: 1, name: /^Declaratie \d+$/ })).toBeVisible();
    await lid.context().close();

    const pen = await signedIn(browser, testInfo, link('penningmeester'));
    await clickThrough(pen.getByRole('link', { name: /^Beoordelen/ }));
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
    await expect(pen.getByLabel('Dagen na de uitgave')).toHaveValue('60');
    await expectNoAxeViolations(pen);
    await screenshot(pen, testInfo, 'settings-declaraties');

    await pen.goto('/declaraties/beoordelen');
    const queue = pen.getByRole('region', { name: 'Wachtrij' });
    const chosen = (description: string) => queue.getByRole('button', { name: new RegExp(description) });
    await expect(chosen('Boodschappen borrel')).toHaveAttribute('aria-pressed', 'true');

    // The declaratie's own page offers the same review.
    await clickThrough(pen.getByRole('link', { name: 'Boodschappen borrel', exact: true }));
    await expect(pen.getByRole('heading', { level: 1, name: /^Declaratie \d+$/ })).toBeVisible();
    await expect(pen.getByRole('button', { name: 'Goedkeuren', exact: true })).toBeVisible();
    await expect(pen.getByRole('button', { name: 'Afwijzen', exact: true })).toBeVisible();
    await expect(pen.getByText(iban(7).slice(0, 4)).first()).toBeVisible();
    await expectNoAxeViolations(pen);
    await screenshot(pen, testInfo, 'declaratie-beoordelen');
    await pen.goBack();

    // On a phone the list comes first and a declaratie opens as its own screen.
    await pen.setViewportSize({ width: 390, height: 844 });
    await expect(pen.getByRole('button', { name: 'Goedkeuren', exact: true })).toBeHidden();
    await chosen('Taxi na feest').click();
    await expect(queue).toBeHidden();
    await expect(pen.getByRole('button', { name: 'Afwijzen', exact: true })).toBeVisible();
    await expectNoAxeViolations(pen);
    await screenshot(pen, testInfo, 'declaraties-beoordelen-telefoon');
    await pen.getByRole('button', { name: 'Terug naar wachtrij' }).click();
    await expect(queue).toBeVisible();
    await pen.setViewportSize({ width: 1440, height: 900 });

    // The keyboard: down to the next declaratie, A to reject it, Escape back, and the reason.
    await pen.locator('body').click({ position: { x: 5, y: 5 } });
    await pen.keyboard.press('ArrowDown');
    await expect(chosen('Taxi na feest')).toHaveAttribute('aria-pressed', 'true');
    await expect(pen.locator('[aria-live="polite"]', { hasText: 'Taxi na feest van' })).toBeAttached();
    await pen.keyboard.press('a');
    const reason = pen.getByRole('textbox', { name: 'Reden' });
    await expect(reason).toBeFocused();
    // Typing in the field fires no shortcut.
    await reason.fill('Geen taxi vergoed');
    await reason.press('g');
    await expect(pen.getByRole('form', { name: 'Goedkeuren en boeken' })).toHaveCount(0);
    await reason.fill('Geen taxi vergoed');
    await expectNoAxeViolations(pen);
    await screenshot(pen, testInfo, 'declaraties-afwijzen');
    const rejected = answered(pen);
    await reason.press('ControlOrMeta+Enter');
    await rejected;

    // The rejected one leaves the queue and the next is chosen.
    await expect(chosen('Taxi na feest')).toHaveCount(0);
    await expect(chosen('Boodschappen borrel')).toHaveAttribute('aria-pressed', 'true');
    await pen.keyboard.press('g');
    const approve = pen.getByRole('form', { name: 'Goedkeuren en boeken' });
    await expect(approve).toBeVisible();
    await pen.keyboard.press('Escape');
    await expect(approve).toHaveCount(0);
    await pen.getByRole('button', { name: 'Goedkeuren', exact: true }).click();
    await approve.getByRole('radio', { name: 'Eigen kosten (reiskosten)' }).click();
    await approve.getByRole('combobox', { name: /Rekening/ }).fill('4010');
    await pen.getByRole('option', { name: /4010/ }).click();
    await approve.getByRole('combobox', { name: 'Kostenplaats' }).click();
    await pen.getByRole('option', { name: /Algemeen/ }).click();
    await expect(approve.getByText('100 Algemeen gaat met deze boeking over budget.')).toBeVisible();
    await expect(pen.getByRole('img', { name: 'Bon: Boodschappen borrel' })).toBeVisible();
    await expectNoAxeViolations(pen);
    await screenshot(pen, testInfo, 'declaratie-budget');
    // Enter books once the focus is out of the fields.
    await pen.evaluate(() => (document.activeElement instanceof HTMLElement ? document.activeElement.blur() : null));
    const approved = answered(pen);
    await pen.keyboard.press('Enter');
    await approved;
    await expect(pen.getByText('Niets te beoordelen')).toBeVisible();
    await expectNoAxeViolations(pen);

    await clickThrough(pen.getByRole('link', { name: 'Alle declaraties' }));
    await expect(pen.getByRole('heading', { level: 1, name: 'Alle declaraties' })).toBeVisible();
    await expect(pen.getByRole('link', { name: 'Declaratie Boodschappen borrel openen' })).toBeVisible();
    await expectNoAxeViolations(pen);
    await screenshot(pen, testInfo, 'declaraties-alle');
    await pen.getByRole('button', { name: 'Status', exact: true }).click();
    const showsRejected = answered(pen);
    await pen.getByRole('option', { name: /Afgewezen/ }).click();
    await expect(pen).toHaveURL(/status%5B%5D=afgewezen/);
    await pen.keyboard.press('Escape');
    await showsRejected;
    await expect(pen.getByRole('link', { name: 'Declaratie Boodschappen borrel openen' })).toHaveCount(0);
    await expectNoAxeViolations(pen);
    await clickThrough(pen.getByRole('button', { name: 'Wis filters' }));
    await pen.getByRole('button', { name: 'Status', exact: true }).click();
    const showsApproved = answered(pen);
    await pen.getByRole('option', { name: /Goedgekeurd/ }).click();
    await expect(pen).toHaveURL(/status%5B%5D=goedgekeurd/);
    await pen.keyboard.press('Escape');
    await showsApproved;
    await clickThrough(pen.getByRole('link', { name: 'Declaratie Boodschappen borrel openen' }));
    await expect(pen.getByText('Goedgekeurd').first()).toBeVisible();
    await expect(pen.getByRole('cell', { name: /4010/ })).toBeVisible();
    await expectNoAxeViolations(pen);
    await screenshot(pen, testInfo, 'declaratie-goedgekeurd');
    await pen.goBack();

    // Paying it with a SEPA payment file, from an ABN AMRO account of the vereniging.
    await pen.goto('/settings/bankrekeningen');
    await pen.getByRole('button', { name: 'Rekening toevoegen' }).click();
    const register = pen.getByRole('dialog');
    await register.getByRole('combobox', { name: 'Grootboekrekening' }).fill('1100');
    await pen.getByRole('option', { name: /1100/ }).click();
    await register.getByLabel('IBAN').fill(iban(1, 'ABNA'));
    await register.getByRole('checkbox', { name: /op naam van de vereniging/ }).click();
    await clickThrough(register.getByRole('button', { name: 'Rekening toevoegen' }));
    await expect(register).toHaveCount(0);

    await clickThrough(pen.getByRole('link', { name: 'Uitbetalen' }));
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
    await clickThrough(pen.getByRole('button', { name: 'SEPA-bestand downloaden' }));
    const file = await downloading;
    expect(file.suggestedFilename()).toMatch(/^OPENCASH-\d+-\d+\.xml$/);
    await expect(
        pen.getByRole('button', { name: 'Boodschappen borrel vrijgeven uit het betaalbestand' }),
    ).toBeVisible();
    await expectNoAxeViolations(pen);
    await screenshot(pen, testInfo, 'declaraties-betaalbestand');
    await clickThrough(pen.getByRole('button', { name: 'Boodschappen borrel vrijgeven uit het betaalbestand' }));
    await expect(pen.getByRole('checkbox', { name: 'Boodschappen borrel kiezen' })).toBeVisible();

    await pen.getByRole('button', { name: /Sam Proef/ }).click();
    await pen.getByRole('menuitem', { name: 'Taal' }).click();
    await clickThrough(pen.getByRole('menuitemradio', { name: 'English' }));
    await expect(pen.locator('html')).toHaveAttribute('lang', 'en');
    await expect(pen.getByRole('heading', { level: 1, name: 'Pay out' })).toBeVisible();
    await pen.getByRole('checkbox', { name: 'Choose Boodschappen borrel' }).click();
    await expect(pen.getByRole('button', { name: 'Download SEPA file' })).toBeEnabled();
    await expectNoAxeViolations(pen);
    await screenshot(pen, testInfo, 'declaraties-uitbetalen-en');
    await pen.context().close();
});
