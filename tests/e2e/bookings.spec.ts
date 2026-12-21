// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { invoice } from './pdf';
import { answered, clickThrough, screenshot, signInAsPenningmeester } from './session';

test('the penningmeester books Geld uit and a memoriaal and sees them in Boekingen', async ({ page }, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);

    await clickThrough(page.getByRole('link', { name: 'Boekingen' }));
    await expect(page.getByRole('heading', { level: 1, name: 'Boekingen' })).toBeVisible();
    await expect(page.getByText('Nog geen boekingen')).toBeVisible();
    await expectNoAxeViolations(page);

    await clickThrough(page.getByRole('link', { name: 'Nieuwe boeking', exact: true }).first());
    await expect(page.getByRole('heading', { level: 1, name: 'Nieuwe boeking' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'nieuwe-boeking');

    // Geld uit: the category picker finds an account by its number and offers only lasten.
    const category = page.getByRole('combobox', { name: /Categorie/ }).first();
    await category.fill('8000');
    await expect(page.getByRole('option')).toHaveCount(0);
    await category.fill('4010');
    await page.getByRole('option', { name: /4010/ }).click();
    await page
        .getByRole('textbox', { name: /Bedrag/ })
        .first()
        .fill('34,95');
    await page.getByLabel('Omschrijving').fill('Taart bestuurswissel');
    await clickThrough(page.getByRole('button', { name: 'Boeken' }));

    await expect(page.getByRole('heading', { level: 1, name: 'Boekingen' })).toBeVisible();
    await expect(page.getByRole('cell', { name: /Taart bestuurswissel/ })).toBeVisible();
    await expect(page.getByRole('cell', { name: '€ 34,95' })).toBeVisible();
    await expect(page.getByRole('cell', { name: '100 Algemeen' })).toBeVisible();
    await expectNoAxeViolations(page);

    // Memoriaal: Boeken waits until debet and credit are equal.
    await page.getByRole('link', { name: 'Nieuwe boeking', exact: true }).first().click();
    await page.getByRole('tab', { name: 'Memoriaal' }).click();
    const accounts = page.getByRole('combobox', { name: /Rekening/ });
    await accounts.nth(0).fill('1240');
    await page.getByRole('option', { name: /1240/ }).click();
    await accounts.nth(1).fill('1100');
    await page.getByRole('option', { name: /1100/ }).click();
    await page.getByRole('textbox', { name: /Debet/ }).first().fill('600');
    await page
        .getByRole('textbox', { name: /Credit/ })
        .nth(1)
        .fill('500');
    await page.getByLabel('Omschrijving').fill('Vooruitbetaalde zaalhuur');
    const book = page.getByRole('button', { name: 'Boeken' });
    await expect(page.getByText('Verschil € 100,00')).toBeVisible();
    await expect(book).toBeDisabled();
    await expectNoAxeViolations(page);
    await page
        .getByRole('textbox', { name: /Credit/ })
        .nth(1)
        .fill('600');
    await expect(page.getByText('In balans')).toBeVisible();
    await clickThrough(book);

    await expect(page.getByRole('cell', { name: /Vooruitbetaalde zaalhuur/ })).toBeVisible();
    await expect(page.getByText('2 boekingen')).toBeVisible();
    await screenshot(page, testInfo, 'boekingen');

    // Search runs on the server over the decrypted descriptions of the boekjaar.
    const search = page.getByRole('searchbox', { name: /Zoeken in/ });
    const searched = answered(page);
    await search.fill('TAART');
    await searched;
    await expect(page).toHaveURL(/zoek=TAART/);
    await expect(page.getByText('1 boeking', { exact: true })).toBeVisible();
    await expect(page.getByRole('cell', { name: /Taart bestuurswissel/ })).toBeVisible();
    await expect(page.getByRole('cell', { name: /Vooruitbetaalde zaalhuur/ })).toHaveCount(0);
    await expectNoAxeViolations(page);
    const searchedAgain = answered(page);
    await search.fill('lustrum');
    await searchedAgain;
    await expect(page.getByText('Geen resultaten')).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'boekingen-zoeken');
    await clickThrough(page.getByRole('button', { name: 'Wis filters' }));
    await page.getByRole('button', { name: 'Soort', exact: true }).click();
    const memoriaal = answered(page);
    await page.getByRole('option', { name: /Memoriaal/ }).click();
    await expect(page).toHaveURL(/soort%5B%5D=memoriaal/);
    await page.keyboard.press('Escape');
    await memoriaal;
    // The kind follows the money: a memoriaal that pays from the bank lists as Geld uit.
    await expect(page.getByText('Geen resultaten')).toBeVisible();
    await page.getByRole('button', { name: /^Soort/ }).click();
    const geldUit = answered(page);
    await page.getByRole('option', { name: /Geld uit/ }).click();
    await expect(page).toHaveURL(/soort%5B%5D=uit/);
    await page.keyboard.press('Escape');
    await geldUit;
    await expect(page.getByText('2 boekingen')).toBeVisible();
    await expect(page.getByRole('cell', { name: /Vooruitbetaalde zaalhuur/ })).toBeVisible();
    await expect(page.getByRole('cell', { name: /Taart bestuurswissel/ })).toBeVisible();
    await page.getByRole('button', { name: 'Sorteren op bedrag' }).click();
    await page.getByRole('menuitem', { name: 'Oplopend' }).click();
    await expect(page).toHaveURL(/sort=bedrag&dir=asc/);
    await expectNoAxeViolations(page);
});

test('a concept keeps a half-filled booking for its author until Boeken posts it', async ({ page }, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);

    await page.getByRole('link', { name: 'Boekingen' }).click();
    await page.getByRole('link', { name: 'Nieuwe boeking', exact: true }).first().click();
    await page
        .getByRole('combobox', { name: /Categorie/ })
        .first()
        .fill('4010');
    await page.getByRole('option', { name: /4010/ }).click();
    await page
        .getByRole('textbox', { name: /Bedrag/ })
        .first()
        .fill('12,50');
    await clickThrough(page.getByRole('button', { name: 'Bewaren als concept' }));

    await expect(page.getByRole('heading', { level: 1, name: 'Concepten' })).toBeVisible();
    await expect(page.getByRole('link', { name: 'Concepten, 1 open' })).toBeVisible();
    await expect(page.getByRole('cell', { name: '€ 12,50' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'concepten');

    await clickThrough(page.getByRole('link', { name: 'Geld uit' }));
    await expect(page.getByRole('combobox', { name: /Categorie/ }).first()).toHaveValue(/4010/);
    await page.getByLabel('Omschrijving').fill('Koffie');
    await clickThrough(page.getByRole('button', { name: 'Boeken' }));

    await expect(page.getByRole('heading', { level: 1, name: 'Boekingen' })).toBeVisible();
    await expect(page.getByRole('cell', { name: /Koffie/ })).toBeVisible();
    await expect(page.getByRole('link', { name: 'Concepten, 0 open' })).toBeVisible();
});

test('an entry opens as a page and Corrigeren posts the reversal and the corrected entry', async ({
    page,
}, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);

    await page.getByRole('link', { name: 'Boekingen' }).click();
    await page.getByRole('link', { name: 'Nieuwe boeking', exact: true }).first().click();
    await page
        .getByRole('combobox', { name: /Categorie/ })
        .first()
        .fill('4300');
    await page.getByRole('option', { name: /4300/ }).click();
    await page
        .getByRole('textbox', { name: /Bedrag/ })
        .first()
        .fill('245');
    await page.getByLabel('Omschrijving').fill('Drukwerk almanak');
    await page.getByRole('button', { name: 'Boeken' }).click();

    await clickThrough(page.getByRole('link', { name: 'Boeking 2026-0001 openen' }).first());
    await expect(page.getByRole('heading', { level: 1, name: 'Boeking 2026-0001' })).toBeVisible();
    await expect(page.getByRole('main').getByText('Sam Proef')).toBeVisible();
    await page.getByRole('button', { name: 'Document toevoegen' }).click();
    await page
        .getByLabel('Nieuw bestand')
        .setInputFiles({ name: 'factuur-drukkerij.pdf', mimeType: 'application/pdf', buffer: invoice('Drukwerk') });
    const added = answered(page, /^\/boekingen\/[^/]+$/);
    await page.getByRole('dialog').getByRole('button', { name: 'Document toevoegen' }).click();
    await added;
    await expect(page.getByText('factuur-drukkerij.pdf', { exact: true })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'boeking-met-document-naam');

    // A line's account opens the account's page in the entry's boekjaar, with the entry among its lines.
    await clickThrough(page.getByRole('link', { name: /^Rekening 4300 .* openen$/ }));
    await expect(page.getByRole('heading', { level: 1, name: /^4300 / })).toBeVisible();
    const opened = answered(page, /^\/boekingen\/[^/]+$/);
    await page.getByRole('link', { name: 'Boeking 2026-0001 openen' }).click();
    await opened;
    await expect(page.getByRole('heading', { level: 1, name: 'Boeking 2026-0001' })).toBeVisible();

    await clickThrough(page.getByRole('link', { name: 'Corrigeren' }));
    await expect(page.getByRole('heading', { level: 1, name: 'Boeking 2026-0001 corrigeren' })).toBeVisible();
    await page.getByRole('textbox', { name: /Debet/ }).first().fill('254');
    await page
        .getByRole('textbox', { name: /Credit/ })
        .nth(1)
        .fill('254');
    await page.getByLabel('Reden').fill('Verkeerd bedrag.');
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'corrigeren');
    await clickThrough(page.getByRole('button', { name: 'Corrigeren en boeken' }));

    await expect(page.getByRole('heading', { level: 1, name: 'Boeking 2026-0003' })).toBeVisible();
    await expect(page.getByText('Verkeerd bedrag.')).toBeVisible();
    await expect(page.getByRole('link', { name: '2026-0001' })).toBeVisible();
    await expect(page.getByRole('cell', { name: '€ 254,00' }).first()).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'boeking');

    await clickThrough(page.getByRole('link', { name: '2026-0001' }));
    await expect(page.getByRole('link', { name: '2026-0002' })).toBeVisible();
    await expect(page.getByRole('link', { name: '2026-0003' })).toBeVisible();
    await expect(page.getByRole('link', { name: 'Corrigeren' })).toHaveCount(0);
});

test('a booking dated in a closed boekjaar says so under Datum', async ({ page }, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);

    // The boekjaar that holds today closes once the next one is open, with a reason for the open year-end points.
    await page.getByRole('link', { name: 'Instellingen' }).click();
    await page.getByRole('link', { name: 'Boekjaren' }).click();
    await page.getByRole('button', { name: 'Volgend boekjaar openen' }).click();
    await clickThrough(page.getByRole('dialog').getByRole('button', { name: 'Volgend boekjaar openen' }));
    await expect(page.getByRole('table', { name: 'Boekjaren' }).locator('tbody tr')).toHaveCount(2);
    await page
        .getByRole('button', { name: /afsluiten\?$/ })
        .last()
        .click();
    const closing = page.getByRole('alertdialog');
    await closing.getByRole('button', { name: 'Afsluiten' }).click();
    await closing.getByLabel('Reden').fill('Synthetisch: de kas wordt in januari geteld');
    await clickThrough(closing.getByRole('button', { name: 'Afsluiten' }));
    await expect(closing).toHaveCount(0);
    await expect(page.getByText('Afgesloten')).toBeVisible();

    await page.getByRole('link', { name: 'Boekingen' }).click();
    await page.getByRole('link', { name: 'Nieuwe boeking', exact: true }).first().click();
    await page
        .getByRole('combobox', { name: /Categorie/ })
        .first()
        .fill('4010');
    await page.getByRole('option', { name: /4010/ }).click();
    await page
        .getByRole('textbox', { name: /Bedrag/ })
        .first()
        .fill('12,50');
    await page.getByLabel('Omschrijving').fill('Taart');
    await clickThrough(page.getByRole('button', { name: 'Boeken' }));

    const message = 'Deze datum valt niet in een open boekjaar.';
    const date = page.getByRole('button', { name: 'Datum', exact: true });
    await expect(page.getByRole('alert').filter({ hasText: message })).toBeVisible();
    await expect(date).toHaveAttribute('aria-invalid', 'true');
    await expect(date).toHaveAccessibleDescription(message);
    await expect(page.getByLabel('Omschrijving')).toHaveValue('Taart');
    await expectNoAxeViolations(page);
});

test('a btw-plichtige vereniging books Geld uit with the btw on its own line', async ({ page }, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);

    await page.getByRole('link', { name: 'Instellingen' }).click();
    await page.getByRole('link', { name: 'Btw en vpb' }).click();
    await page.getByRole('button', { name: 'Wijzigen' }).click();
    await page.getByRole('button', { name: 'Ingangsdatum' }).click();
    // Today lies in the test vereniging's first boekjaar, so the status holds for today's booking.
    await page.locator('[data-today]').getByRole('button').click();
    await page.getByRole('radio', { name: 'Btw-plichtig', exact: true }).click();
    await clickThrough(page.getByRole('button', { name: 'Status vastleggen' }));
    // Exact: "Niet btw-plichtig" also holds the words.
    await expect(page.getByRole('dialog', { name: 'Btw-status' })).toBeHidden();
    await expect(page.getByText('Btw-plichtig', { exact: true })).toBeVisible();

    await clickThrough(page.getByRole('link', { name: 'Boekingen' }));
    // Text on the Btw page may name "nieuwe boekingen" as well, so the click waits for the list and
    // matches the button's name exactly.
    await expect(page.getByRole('heading', { level: 1, name: 'Boekingen' })).toBeVisible();
    await page.getByRole('link', { name: 'Nieuwe boeking', exact: true }).first().click();
    await page
        .getByRole('combobox', { name: /Categorie/ })
        .first()
        .fill('4010');
    await page.getByRole('option', { name: /4010/ }).click();
    await page
        .getByRole('textbox', { name: /Bedrag incl. btw/ })
        .first()
        .fill('121');
    await page.getByLabel('Omschrijving').fill('Taart');
    // The tariff proposes the btw; the amount on the invoice replaces it, and a gap of more than a
    // cent asks for a reason.
    const btwAmount = page.getByRole('textbox', { name: /Btw-bedrag/ }).first();
    await expect(btwAmount).toHaveValue('21,00');
    await btwAmount.fill('21,01');
    await expect(page.getByText('Btw wijkt af van het tarief')).toHaveCount(0);
    await btwAmount.fill('21,05');
    await expect(page.getByText('Btw wijkt af van het tarief')).toBeVisible();
    await expect(page.getByText('Regel 1: € 0,05 verschil.')).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'nieuwe-boeking-btw');
    await page.getByLabel('Reden voor het afwijkende btw-bedrag').fill('Factuur rondt per regel af');
    await page.getByRole('button', { name: 'Boeken' }).click();

    await clickThrough(page.getByRole('link', { name: 'Boeking 2026-0001 openen' }).first());
    await expect(page.getByRole('rowheader', { name: /1610/ })).toBeVisible();
    await expect(page.getByRole('cell', { name: '€ 21,05' })).toBeVisible();
    await expect(page.getByRole('cell', { name: '€ 99,95' })).toBeVisible();
    await expect(page.getByText('Factuur rondt per regel af')).toBeVisible();
    await expectNoAxeViolations(page);

    // The btw overview of the tijdvak counts the voorbelasting in 5b and opens its lines.
    await clickThrough(page.getByRole('link', { name: 'Btw', exact: true }));
    await expect(page.getByRole('heading', { level: 1, name: 'Btw' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'rapporten-btw');
    await clickThrough(page.getByRole('link', { name: /€ 22 exact € 21,05 ?, Regels van rubriek 5b openen/ }));
    await expect(page.getByRole('heading', { level: 2, name: 'Regels van rubriek 5b' })).toBeVisible();
    // Each line names its booking by description, with the entry number under it.
    const drillLines = page.getByRole('table', { name: 'Regels van rubriek 5b' });
    await expect(drillLines.getByRole('rowheader', { name: /Taart/ })).toHaveCount(2);
    await expect(drillLines.getByRole('link', { name: '2026-0001' }).first()).toBeVisible();
    await expectNoAxeViolations(page);
    // Another tijdvak opens without the lines of this one.
    await page.getByRole('combobox', { name: 'Tijdvak' }).click();
    await clickThrough(page.getByRole('option', { selected: false }).first());
    await expect(page).toHaveURL(/\/rapporten\/btw\?tijdvak=\d{4}-\d{2}-\d{2}$/);
    await expect(page.getByRole('heading', { level: 2, name: 'Regels van rubriek 5b' })).toHaveCount(0);
    await expect(page.getByRole('link', { name: /Regels van rubriek/ })).toHaveCount(0);

    // A correction keeps the rubriek of each line, which the form shows and does not let change.
    await page.getByRole('link', { name: 'Boekingen' }).click();
    await page.getByRole('link', { name: 'Boeking 2026-0001 openen' }).first().click();
    await clickThrough(page.getByRole('link', { name: 'Corrigeren' }));
    await expect(page.getByRole('heading', { level: 1, name: 'Boeking 2026-0001 corrigeren' })).toBeVisible();
    await expect(page.getByText('Btw-rubriek 5b: Voorbelasting')).toHaveCount(2);
    await page.getByLabel('Reden').fill('Factuur opnieuw ingevoerd.');
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'corrigeren-btw');
    await clickThrough(page.getByRole('button', { name: 'Corrigeren en boeken' }));
    await expect(page.getByRole('heading', { level: 1, name: 'Boeking 2026-0003' })).toBeVisible();
});

test('a receipt the server cannot read posts nothing and the form keeps what was typed', async ({ page }, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);

    await page.getByRole('link', { name: 'Boekingen' }).click();
    await clickThrough(page.getByRole('link', { name: 'Nieuwe boeking', exact: true }).first());
    await expect(page.getByRole('heading', { level: 1, name: 'Nieuwe boeking' })).toBeVisible();
    const category = page.getByRole('combobox', { name: /Categorie/ }).first();
    await category.fill('4010');
    await page.getByRole('option', { name: /4010/ }).click();
    const amount = page.getByRole('textbox', { name: /Bedrag/ }).first();
    await amount.fill('34,95');
    await page.getByLabel('Omschrijving').fill('Taart bestuurswissel');
    await page.getByLabel('Document').setInputFiles({
        name: 'kapot.png',
        mimeType: 'image/png',
        buffer: Buffer.from('\x89PNG\r\n\x1a\nbroken', 'latin1'),
    });
    await clickThrough(page.getByRole('button', { name: 'Boeken' }));

    await expect(page.getByText('Dit bestand is niet te lezen.')).toBeVisible();
    await expect(page.getByRole('heading', { level: 1, name: 'Nieuwe boeking' })).toBeVisible();
    await expect(page.getByLabel('Omschrijving')).toHaveValue('Taart bestuurswissel');
    await expect(amount).toHaveValue('34,95');
    await expect(page.getByLabel('Document')).toHaveAttribute('aria-invalid', 'true');
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'boeking-bestand-geweigerd');

    await clickThrough(page.getByRole('link', { name: 'Boekingen' }).first());
    await expect(page.getByText('Nog geen boekingen')).toBeVisible();
});

test('every booking tab takes a receipt', async ({ page }, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);

    await page.getByRole('link', { name: 'Boekingen' }).click();
    await clickThrough(page.getByRole('link', { name: 'Nieuwe boeking', exact: true }).first());
    await expect(page.getByRole('heading', { level: 1, name: 'Nieuwe boeking' })).toBeVisible();
    for (const tab of ['Geld uit', 'Geld in', 'Overboeking', 'Memoriaal']) {
        await page.getByRole('tab', { name: tab }).click();
        const panel = page.getByRole('tabpanel', { name: tab });
        await expect(panel.getByLabel('Document')).toBeAttached();
        await expect(panel.getByText('Bestand kiezen of foto maken')).toBeVisible();
        await expectNoAxeViolations(page);
        await screenshot(page, testInfo, `boeking-bon-${tab.toLowerCase().replace(' ', '-')}`);
    }
});

test('the penningmeester takes a description out of a posted entry and the booking stays', async ({
    page,
}, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);

    await page.getByRole('link', { name: 'Boekingen' }).click();
    await page.getByRole('link', { name: 'Nieuwe boeking', exact: true }).first().click();
    await page
        .getByRole('combobox', { name: /Categorie/ })
        .first()
        .fill('4010');
    await page.getByRole('option', { name: /4010/ }).click();
    await page
        .getByRole('textbox', { name: /Bedrag/ })
        .first()
        .fill('18');
    await page.getByLabel('Omschrijving').fill('Borrel, voorgeschoten door Synthetisch Lid');
    await page.getByRole('button', { name: 'Boeken' }).click();
    await page
        .getByRole('link', { name: /Boeking .* openen/ })
        .first()
        .click();

    await page.getByRole('button', { name: 'Gegevens verwijderen' }).click();
    const dialog = page.getByRole('dialog');
    await dialog.getByRole('combobox', { name: 'Wat' }).click();
    await page.getByRole('option', { name: 'Omschrijving' }).click();
    await dialog.getByRole('combobox', { name: 'Waarom' }).click();
    await page.getByRole('option', { name: 'De wet vraagt het' }).click();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'gegevens-verwijderen');
    await clickThrough(dialog.getByRole('button', { name: 'Gegevens verwijderen' }));

    await expect(page.getByRole('dialog')).toHaveCount(0);
    await expect(page.getByText('[verwijderd]').first()).toBeVisible();
    await expect(page.getByText(/Synthetisch Lid/)).toHaveCount(0);
    await expect(page.getByRole('cell', { name: '€ 18,00' }).first()).toBeVisible();
    await expect(page.getByRole('button', { name: 'Gegevens verwijderen' })).toHaveCount(0);
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'boeking-verwijderd');
});
