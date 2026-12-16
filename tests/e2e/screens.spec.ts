// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { screens } from './screens';

for (const { slug, path } of screens) {
    test(`the ${slug} screen has one h1 and passes the axe scan`, async ({ page }) => {
        await page.goto(path);
        await expect(page.getByRole('heading', { level: 1 })).toHaveCount(1);
        await expect(page.getByRole('main')).toHaveCount(1);
        await expectNoAxeViolations(page);
    });

    test(`the ${slug} screen reflows at 320 px`, async ({ page }) => {
        await page.setViewportSize({ width: 320, height: 640 });
        await page.goto(path);
        await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
        expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(320);
    });
}

for (const path of ['/_fixtures/mail', '/_fixtures/mail?soort=code']) {
    test(`the e-mail ${path} has the OpenCash logo and passes the axe scan`, async ({ page }) => {
        await page.goto(path);
        await expect(page.getByRole('img', { name: 'OpenCash' })).toHaveCount(1);
        await expectNoAxeViolations(page);
    });
}

test('the signup code takes six digits and waits before a new code', async ({ page }) => {
    await page.goto('/_fixtures/aanmelden?stap=2');
    const code = page.getByRole('textbox', { name: 'Code uit de e-mail' });
    await code.pressSequentially('12a3456');
    await expect(code).toHaveValue('123456');
    await expect(page.getByRole('button', { name: 'Nieuwe code sturen' })).toBeDisabled();
});

test('a wrong signup code says how many attempts are left', async ({ page }) => {
    await page.goto('/_fixtures/aanmelden?stap=2&code=fout');
    const code = page.getByRole('textbox', { name: 'Code uit de e-mail' });
    await expect(code).toHaveAttribute('aria-invalid', 'true');
    await expect(code).toHaveAccessibleDescription(/Nog 2 pogingen/);
});

test('the passkey step follows the code step of the signup', async ({ page }) => {
    await page.goto('/_fixtures/aanmelden?stap=3');
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('Passkey');
    await expect(page.getByRole('button', { name: 'Passkey aanmaken' })).toBeVisible();
});

test('only the penningmeester gets the review actions of a waiting declaratie', async ({ page }) => {
    await page.goto('/_fixtures/declaraties/19');
    await expect(page.getByRole('button', { name: 'Goedkeuren' })).toBeVisible();
    await expect(page.getByText('NL02 •••• •••• ••67 89')).toBeVisible();
    await page.goto('/_fixtures/declaraties/19?role=declaratieIndiener');
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('Declaratie 19');
    await expect(page.getByRole('button', { name: 'Goedkeuren' })).toHaveCount(0);
    await page.goto('/_fixtures/declaraties/14');
    await expect(page.getByRole('button', { name: 'Goedkeuren' })).toHaveCount(0);
});

test('a declaratie opens its page from its row', async ({ page }) => {
    await page.goto('/_fixtures/declaraties');
    await page.getByRole('link', { name: 'Declaratie Treinkaartje sponsorgesprek openen' }).click();
    await expect(page).toHaveURL(/\/_fixtures\/declaraties\/17$/);
});

test('the receivable card opens the saldibalans of the debiteuren', async ({ page }) => {
    await page.goto('/_fixtures/home');
    await page.getByRole('link', { name: 'Te ontvangen openen' }).click();
    await expect(page).toHaveURL(/saldibalans\?rekeningen=debiteuren$/);
    await expect(page.getByRole('link', { name: /Rekening 1200 Debiteuren openen/ })).toBeVisible();
    await expect(page.getByRole('link', { name: /Rekening 1100/ })).toHaveCount(0);
});

test('the signup waits for the recovery codes to be kept', async ({ page, context }) => {
    await context.grantPermissions(['clipboard-read', 'clipboard-write']);
    await page.goto('/_fixtures/aanmelden?stap=4');
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('Herstelcodes');
    const next = page.getByRole('button', { name: 'Volgende' });
    await expect(next).toHaveAttribute('aria-disabled', 'true');
    await page.getByRole('button', { name: 'Kopiëren' }).click();
    await expect(page.getByRole('status')).toHaveText('Gekopieerd.');
    await expect(next).not.toHaveAttribute('aria-disabled', 'true');
    await expect(next).toHaveAttribute('href', '/_fixtures/aanmelden?stap=5');
});

test('a kostenplaats in the report opens to its subkostenplaatsen', async ({ page }) => {
    await page.goto('/_fixtures/rapporten/kostenplaatsen');
    const gala = page.getByRole('link', { name: '310.01 Gala' });
    await expect(gala).toBeHidden();
    await expect(page.getByRole('row', { name: /330 Lustrumcommissie Inactief/ })).toContainText('€ 0,00');
    await page.getByRole('button', { name: 'Subkostenplaatsen van Activiteitencommissie' }).click();
    await expect(page.getByRole('link', { name: 'Zonder subkostenplaats' })).toBeVisible();
    await gala.click();
    await expect(page).toHaveURL(/kostenplaatsen\/3\?subkostenplaats=Gala$/);
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('310 Activiteitencommissie');
    await expect(page.getByRole('heading', { name: 'Regels van Gala' })).toBeVisible();
});

test('the subkostenplaats of a line follows its kostenplaats and leaves out inactive ones', async ({ page }) => {
    await page.goto('/_fixtures/boekingen/nieuw?soort=uit&state=split');
    const subkostenplaats = page.getByRole('combobox', { name: 'Subkostenplaats Regel 1' });
    await expect(subkostenplaats).toHaveValue('310.01 Gala');
    await subkostenplaats.click();
    await expect(page.getByRole('option', { name: '310.02 Introweek' })).toBeVisible();
    await expect(page.getByRole('option', { name: /Kerstdiner/ })).toHaveCount(0);
    await page.keyboard.press('Escape');
    const kostenplaats = page.getByRole('combobox', { name: 'Kostenplaats Regel 1', exact: true });
    await kostenplaats.fill('33');
    await expect(page.getByRole('option')).toHaveCount(0);
    await kostenplaats.fill('210');
    await expect(page.getByRole('option')).toHaveCount(1);
    await page.getByRole('option', { name: '210 Borrel' }).click();
    await expect(subkostenplaats).toHaveValue('Geen subkostenplaats');
    await subkostenplaats.click();
    await expect(page.getByRole('option', { name: '210.01 Borrel november' })).toBeVisible();
    await expect(page.getByRole('option', { name: /Gala/ })).toHaveCount(0);
});

test('without subkostenplaatsen the lines have no subkostenplaats', async ({ page }) => {
    await page.goto('/_fixtures/boekingen/nieuw?soort=uit&state=split&subkostenplaatsen=uit');
    await expect(page.getByRole('combobox', { name: 'Kostenplaats Regel 1', exact: true })).toBeVisible();
    await expect(page.getByRole('combobox', { name: /Subkostenplaats/ })).toHaveCount(0);
});

test('the penningmeester sets the account and kostenplaats when approving', async ({ page }) => {
    await page.goto('/_fixtures/declaraties/19');
    await page.getByRole('button', { name: 'Goedkeuren' }).click();
    const dialog = page.getByRole('dialog');
    await expect(dialog.getByRole('combobox', { name: 'Categorie' })).toBeVisible();
    await expect(dialog.getByRole('combobox', { name: 'Kostenplaats', exact: true })).toBeVisible();
    await expect(dialog.getByRole('combobox', { name: 'Subkostenplaats' })).toBeVisible();
    await page.goto('/_fixtures/declaraties');
    await page.getByRole('button', { name: 'Nieuwe declaratie' }).click();
    const form = page.getByRole('dialog');
    await expect(form.getByLabel('Naam rekeninghouder')).toBeVisible();
    await expect(form.getByRole('combobox')).toHaveCount(0);
});

test('only the penningmeester manages the kostenplaatsen', async ({ page }) => {
    await page.goto('/_fixtures/instellingen/kostenplaatsen');
    await expect(page.getByRole('button', { name: 'Kostenplaats toevoegen', exact: true })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Subkostenplaats toevoegen' })).toBeVisible();
    await page.goto('/_fixtures/instellingen/kostenplaatsen?role=bestuur');
    await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Kostenplaats toevoegen', exact: true })).toHaveCount(0);
    await expect(page.getByRole('button', { name: 'Subkostenplaats toevoegen' })).toHaveCount(0);
    await expect(page.getByRole('switch', { name: 'Reiscommissie is een commissie' })).toBeDisabled();
    await expect(page.getByRole('textbox', { name: 'Nummer van Borrel', exact: true })).toHaveCount(0);
});

test('the kostenplaatsen have a number and an Actief switch with a filter', async ({ page }) => {
    await page.goto('/_fixtures/instellingen/kostenplaatsen');
    await expect(page.getByRole('textbox', { name: 'Nummer van Borrel', exact: true })).toHaveValue('210');
    await expect(page.getByRole('textbox', { name: 'Nummer van Borrel november' })).toHaveValue('01');
    await expect(page.getByRole('switch', { name: 'Algemeen actief' })).toBeDisabled();
    await page.getByRole('combobox', { name: 'Tonen' }).click();
    await page.getByRole('option', { name: 'Inactief' }).click();
    await expect(page.getByRole('rowheader', { name: /Lustrumcommissie/ })).toContainText('Inactief');
    await expect(page.getByRole('rowheader', { name: /Kerstdiner/ })).toBeVisible();
    await expect(page.getByRole('rowheader', { name: /Borrel/ })).toHaveCount(0);
});

test('the btw report reads like the aangifte and opens the lines behind a figure', async ({ page }) => {
    await page.goto('/_fixtures/rapporten/btw');
    for (const section of ['Prestaties binnenland', 'Verleggingsregelingen binnenland', 'Voorbelasting en totaal']) {
        await expect(page.getByRole('columnheader', { name: section })).toBeVisible();
    }
    await expect(page.getByRole('row', { name: /^1c / })).toContainText('0');
    await expect(page.getByText('OpenCash toont alleen de cijfers en dient niets in.')).toBeVisible();
    await page.getByRole('link', { name: '€ 124,50, Regels van rubriek 5b openen' }).click();
    await expect(page.getByRole('heading', { name: 'Regels van rubriek 5b' })).toBeVisible();
    await expect(page.getByRole('table', { name: 'Regels van rubriek 5b' }).getByRole('row')).toHaveCount(4);
    await page.getByRole('combobox', { name: 'Tijdvak' }).click();
    await page.getByRole('option', { name: '2026 K4' }).click();
    await expect(page).toHaveURL(/tijdvak=2026(\+|%20)K4/);
    await expect(page.getByRole('link', { name: /Regels van rubriek/ })).toHaveCount(0);
});

test('the aspirant-penningmeester sees what the penningmeester sees and changes nothing', async ({ page }) => {
    await page.goto('/_fixtures/te-verwerken?role=aspirant');
    await expect(page.getByText('Alleen lezen')).toBeVisible();
    await expect(page.getByRole('link', { name: /Beoordelen/ })).toBeVisible();
    await expect(page.getByRole('link', { name: /Concepten/ })).toHaveCount(0);
    await expect(page.getByRole('button', { name: 'Afschrift uploaden' })).toHaveCount(0);
    await expect(page.getByRole('button', { name: /boeken$/ })).toHaveCount(0);
    await page.goto('/_fixtures/declaraties/beoordelen?role=aspirant');
    await expect(page.getByRole('button', { name: 'Goedkeuren' })).toHaveCount(0);
    await page.goto('/_fixtures/boekingen?role=aspirant');
    await expect(page.getByRole('link', { name: 'Nieuwe boeking' })).toHaveCount(0);
    await page.goto('/_fixtures/instellingen/gebruikers?role=aspirant');
    await expect(page.getByRole('button', { name: 'Uitnodigen' })).toHaveCount(0);
    await expect(page.getByRole('switch').first()).toBeDisabled();
    await expect(page.getByRole('row', { name: /Noa de Aspirant/ })).toContainText('Aspirant-penningmeester');
});

test('a booking line on an asset account becomes a fixed asset with its cost and date', async ({ page }) => {
    await page.goto('/_fixtures/boekingen/2026-0026');
    await page.getByRole('button', { name: 'Activum maken van regel 0100 Inventaris' }).click();
    const dialog = page.getByRole('dialog', { name: 'Activum maken' });
    await expect(dialog).toContainText('Aanschafprijs € 1.200,00 op 5 okt 2026');
    await expect(dialog.getByRole('combobox', { name: 'Kostenplaats' })).toHaveValue(/Algemeen/);
    await expect(dialog.getByLabel('Restwaarde')).toHaveValue('0,00');
    await expect(dialog).toContainText('Afschrijving: Lineair');
    await page.goto('/_fixtures/boekingen/2026-0026?role=kascommissie');
    await expect(page.getByRole('button', { name: /Activum maken/ })).toHaveCount(0);
});

test('the fixed asset register meets the balance and the server computes a disposal', async ({ page }) => {
    await page.goto('/_fixtures/vaste-activa');
    await expect(page.getByRole('button', { name: /^Actief toevoegen/ })).toHaveCount(0);
    await expect(page.getByRole('row', { name: /Saldo 0100 Inventaris/ })).toContainText('Sluit aan op de balans');
    await expect(page.getByRole('link', { name: '2026-0026 Geluidsinstallatie' })).toBeVisible();
    await page.getByRole('button', { name: 'Tap-installatie afvoeren of verkopen' }).click();
    const dialog = page.getByRole('dialog');
    await dialog.getByRole('button', { name: 'Verschil berekenen' }).click();
    await expect(dialog.getByRole('status')).toHaveText('Boekverlies € 1.080,00');
    await dialog.getByLabel('Opbrengst').fill('1500');
    await dialog.getByRole('button', { name: 'Verschil berekenen' }).click();
    await expect(dialog.getByRole('status')).toHaveText('Boekwinst € 420,00');
    await page.goto('/_fixtures/vaste-activa?role=kascommissie');
    await expect(page.getByRole('button', { name: /afvoeren of verkopen/ })).toHaveCount(0);
});

test('the year end proposes the depreciation and the resultaatbestemming and prints the equity movement', async ({
    page,
}) => {
    await page.goto('/_fixtures/jaarafsluiting');
    await expect(page.getByRole('table', { name: 'Afschrijvingen' })).toContainText('€ 576,67');
    const bestemming = page.getByRole('table', { name: 'Resultaatbestemming' });
    await expect(bestemming.getByRole('row', { name: /Onttrekking aan Bestemmingsreserve lustrum/ })).toContainText(
        '€ +1.840,00',
    );
    await expect(bestemming.getByRole('row', { name: /Rest naar Algemene reserve/ })).toContainText('€ +1.290,00');
    await expect(page.getByRole('button', { name: 'Resultaatbestemming boeken' })).toBeVisible();
    await expect(page.getByRole('heading', { name: 'Verloop eigen vermogen' })).toBeVisible();
    await expect(page.getByRole('row', { name: /^Algemene reserve/ })).toContainText('€ 6.790,00');
    await page.goto('/_fixtures/jaarafsluiting?role=kascommissie');
    await expect(page.getByRole('button', { name: /boeken$/ })).toHaveCount(0);
});

test('the reserves show their ALV decision, their movement and a release', async ({ page }) => {
    await page.goto('/_fixtures/rapporten/reserves');
    await expect(page.getByRole('heading', { name: '0520 Reserve nieuwe tap' })).toBeVisible();
    await expect(page.getByText('Niet gebruikt sinds 2021')).toBeVisible();
    await expect(page.getByText('Onder de ondergrens van € 6.000,00')).toBeVisible();
    await expect(page.getByText(/Besloten door ALV op 12 mrt 2024/)).toBeVisible();
    await expect(page.getByRole('table', { name: 'Verloop Reserve nieuwe tap' }).getByRole('row')).toHaveCount(6);
    await expect(page.getByRole('button', { name: 'Vrijval Algemene reserve' })).toHaveCount(0);
    await page.getByRole('button', { name: 'Vrijval Reserve nieuwe tap' }).click();
    const dialog = page.getByRole('dialog');
    await expect(dialog).toContainText('€ 2.500,00 gaat bij de volgende resultaatbestemming naar de algemene reserve.');
    await expect(dialog.getByLabel('Reden')).toBeVisible();
    await page.goto('/_fixtures/rapporten/reserves?role=kascommissie');
    await expect(page.getByRole('button', { name: /^Vrijval/ })).toHaveCount(0);
});

test('the budget report groups the kostenplaatsen and compares the budget versions', async ({ page }) => {
    await page.goto('/_fixtures/rapporten/kostenplaatsen');
    const table = page.getByRole('table', { name: 'Begroting 2026-2027' });
    for (const header of ['Begroting', 'Realisatie', 'Verschil']) {
        await expect(table.getByRole('columnheader', { name: header, exact: true })).toBeVisible();
    }
    await expect(table.getByRole('row').nth(2)).toContainText('Totaal');
    for (const group of [
        '100 Bestuurskosten',
        '200 Overige activiteiten',
        '300 Commissies',
        '400 Vaste lasten',
        '900 Buitengewoon',
    ]) {
        await expect(table.getByRole('columnheader', { name: group })).toBeVisible();
    }
    await expect(table.getByRole('row', { name: /Onvoorzien/ })).toContainText('€ 500,00');
    await expect(table.getByRole('row', { name: /340 Almanakcommissie/ })).toContainText('€ +120,00');
    await expect(table.getByRole('row', { name: /310 Activiteitencommissie/ })).toContainText('Over budget');
    await expect(table.getByRole('row', { name: /310 Activiteitencommissie/ })).toContainText('212,40');
    await expect(page.getByRole('table', { name: 'Reserveringen' })).toContainText(
        'Toevoeging aan Bestemmingsreserve lustrum',
    );
    await page.getByRole('combobox', { name: 'Versie' }).click();
    await page.getByRole('option', { name: 'Begroting naast herbegroting' }).click();
    await expect(page).toHaveURL(/versie=vergelijken/);
    await expect(table.getByRole('columnheader', { name: 'Herbegroting (H-ALV)' })).toBeVisible();
    await expect(table.getByRole('columnheader', { name: 'Begroting', exact: true })).toBeVisible();
    await page.getByRole('button', { name: 'Exporteren' }).click();
    for (const format of ['Excel', 'CSV', 'PDF']) {
        await expect(page.getByRole('menuitem', { name: format })).toBeVisible();
    }
});

test('the staat van baten en lasten has no budget per account', async ({ page }) => {
    await page.goto('/_fixtures/rapporten/resultaat');
    await expect(page.getByRole('columnheader', { name: 'Begroot' })).toHaveCount(0);
    await expect(page.getByRole('columnheader', { name: '2025-2026' }).first()).toBeVisible();
});

test('the penningmeester enters the Begroting per kostenplaats and names the groups', async ({ page }) => {
    await page.goto('/_fixtures/instellingen/kostenplaatsen');
    await expect(page.getByLabel('Begrote baten Borrel')).toHaveValue('200,00');
    await expect(page.getByLabel('Begrote lasten Borrel')).toHaveValue('400,00');
    await expect(page.getByRole('row', { name: /Borrel/ }).first()).toContainText('200,00');
    await expect(page.getByLabel('Begrote lasten Onvoorzien')).toHaveValue('500,00');
    await expect(page.getByLabel('Naam groep 900 – 999')).toHaveValue('Buitengewoon');
    await page.goto('/_fixtures/instellingen/kostenplaatsen?role=bestuur');
    await expect(page.getByLabel('Begrote baten Borrel')).toHaveCount(0);
    await expect(page.getByRole('row', { name: /400 – 499/ })).toContainText('Vaste lasten');
});
