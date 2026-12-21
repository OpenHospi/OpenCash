// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from './test';

import { expectNoAxeViolations } from './axe';
import { clickThrough, screenshot, signInAsPenningmeester } from './session';

test('the penningmeester reads the chart of accounts on its RGS codes', async ({ page }, testInfo) => {
    test.setTimeout(120_000);
    await signInAsPenningmeester(page, testInfo);

    await page.getByRole('link', { name: 'Instellingen' }).click();
    await clickThrough(
        page.getByRole('navigation', { name: 'Onderdelen' }).getByRole('link', { name: 'Rekeningschema' }),
    );
    await expect(page.getByRole('heading', { level: 2, name: 'Rekeningschema' })).toBeVisible();
    const lustrum = page.getByRole('row', { name: /0510 Bestemmingsreserve lustrum/ });
    await expect(lustrum).toContainText('BEivBerBer');
    await expect(lustrum).toContainText('Bestemmingsreserve');
    // No later RGS release is loaded, so no move waits.
    await expect(page.getByRole('button', { name: 'Overstap bevestigen' })).toHaveCount(0);
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'rekeningschema');
});

test('the penningmeester adds, edits and switches accounts and makes the numbers longer', async ({
    page,
}, testInfo) => {
    test.setTimeout(120_000);
    await signInAsPenningmeester(page, testInfo);
    await page.goto('/settings/rekeningschema');

    // The search and the Aan, Uit or Alle filter narrow the list in the browser.
    const search = page.getByRole('searchbox', { name: 'Rekeningen zoeken' });
    await search.fill('1120');
    await expect(page.getByRole('switch', { name: /^1120 .* aan$/ })).toBeVisible();
    await expect(page.getByRole('switch', { name: /^1100 .* aan$/ })).toHaveCount(0);
    await page.getByRole('button', { name: 'Aan', exact: true }).click();
    await expect(page.getByText('Geen rekening gevonden')).toBeVisible();
    await page.getByRole('button', { name: 'Alle', exact: true }).click();
    await expectNoAxeViolations(page);
    await search.fill('');

    // 1120 Depositorekening is off by default; the switch turns it on.
    const deposito = page.getByRole('switch', { name: /^1120 .* aan$/ });
    await expect(deposito).not.toBeChecked();
    await clickThrough(deposito);
    await expect(deposito).toBeChecked();

    await page.getByRole('button', { name: 'Rekening toevoegen' }).click();
    const dialog = page.getByRole('dialog', { name: 'Rekening toevoegen' });
    // The codes are found by the words of their description or their heading, under that heading.
    const code = dialog.getByRole('combobox', { name: 'RGS-code' });
    await code.fill('huisvesting huur');
    await expect(page.getByRole('group', { name: 'Huisvestingskosten', exact: true })).toBeVisible();
    await expect(page.getByRole('option', { name: 'Betaalde huur WBedHuiBeh' })).toBeVisible();
    await expectNoAxeViolations(page);
    await code.fill('algemene kosten');
    await page.getByRole('option', { name: 'Algemene kosten WBedAlkOal', exact: true }).click();
    await expect(code).toHaveValue('Algemene kosten (WBedAlkOal)');
    await dialog.getByLabel('Nummer').fill('1990');
    await dialog.getByLabel('Naam', { exact: true }).fill('Kosten kascommissie');
    await clickThrough(dialog.getByRole('button', { name: 'Opslaan' }));
    // A first digit off the side of the code warns, and the penningmeester may keep it.
    await expect(dialog.getByText('Het eerste cijfer past niet bij de RGS-code')).toBeVisible();
    await expectNoAxeViolations(page);
    await dialog.getByRole('checkbox', { name: 'Toch dit nummer gebruiken' }).click();
    await clickThrough(dialog.getByRole('button', { name: 'Opslaan' }));
    await expect(dialog).toBeHidden();
    await expect(page.getByRole('row', { name: /1990 Kosten kascommissie/ })).toContainText('WBedAlkOal');

    await page.getByRole('button', { name: 'Acties voor 1990 Kosten kascommissie' }).click();
    await page.getByRole('menuitem', { name: 'Wijzigen' }).click();
    const edit = page.getByRole('dialog', { name: '1990 Kosten kascommissie wijzigen' });
    await edit.getByLabel('Nummer').fill('4990');
    await edit.getByLabel('Naam in het Engels').fill('Audit committee costs');
    await clickThrough(edit.getByRole('button', { name: 'Opslaan' }));
    await expect(edit).toBeHidden();
    await expect(page.getByRole('row', { name: /4990 Kosten kascommissie/ })).toBeVisible();

    // The number length sits in the page's own menu.
    await page.getByRole('button', { name: 'Acties voor Rekeningschema' }).click();
    await page.getByRole('menuitem', { name: 'Langer maken' }).click();
    const length = page.getByRole('dialog', { name: 'Rekeningnummers langer maken' });
    await clickThrough(length.getByRole('button', { name: 'Langer maken' }));
    await expect(length).toBeHidden();
    await expect(page.getByRole('row', { name: /49900 Kosten kascommissie/ })).toBeVisible();
    await expectNoAxeViolations(page);
});

test('the penningmeester chooses a code for each account a later RGS release leaves open', async ({ page }) => {
    await page.goto('/_fixtures/rekeningschema');
    await expect(page.getByText('RGS 3.10 staat klaar')).toBeVisible();

    const split = page.getByRole('combobox', { name: '4200 Huur verenigingsruimte (nu WBedHuiBeh)' });
    await split.click();
    await expect(page.getByRole('option')).toHaveCount(2);
    await page.getByRole('option', { name: 'Leefbaarheid WBedHuiLee' }).click();
    await expect(split).toHaveValue('Leefbaarheid (WBedHuiLee)');

    const unmapped = page.getByRole('combobox', { name: '4290 Overige huisvestingskosten (nu WBedHuiOhvOhv)' });
    await unmapped.fill('WBedHuiOnt');
    await page.getByRole('option', { name: 'Onderhoud terreinen WBedHuiOnt', exact: true }).click();
    await expect(unmapped).toHaveValue('Onderhoud terreinen (WBedHuiOnt)');
    await expectNoAxeViolations(page);
    await expect(page.getByRole('button', { name: 'Overstap bevestigen' })).toBeEnabled();

    await page.goto('/_fixtures/rekeningschema?state=bevestigd');
    await expect(page.getByText('Vanaf het volgende boekjaar: RGS 3.10')).toBeVisible();
    await expect(page.getByRole('button', { name: 'Keuze opslaan' })).toBeVisible();

    await page.goto('/_fixtures/rekeningschema?role=bestuur');
    await expect(page.getByText('RGS 3.10 staat klaar')).toBeVisible();
    await expect(page.getByRole('combobox')).toHaveCount(0);
});

test('turning off Debiteuren under a marked Congressus profile links to the Mollie settings', async ({
    page,
}, testInfo) => {
    // The journeys have no Mollie to mark a profile at, so the switch's PATCH gets the refusal the
    // server gives then: the fixture page again, with the error on `enabled`.
    await page.route('**/accounts/*', async (route) => {
        const response = await route.fetch({
            url: new URL('/_fixtures/rekeningschema', page.url()).href,
            method: 'GET',
        });
        const data = (await response.json()) as { props: Record<string, unknown> };
        data.props = { ...data.props, errors: { enabled: 'accountCongressusDebiteuren' } };
        await route.fulfill({ response, json: data });
    });
    await page.goto('/_fixtures/rekeningschema');

    await page.getByRole('switch', { name: /^1200 .* aan$/ }).click();
    const row = page.getByRole('row', { name: /1200 Debiteuren/ }).first();
    await expect(row).toContainText('Betalingen via Congressus komen op Debiteuren.');
    await expect(row.getByRole('link', { name: 'Naar de Mollie-instellingen' })).toHaveAttribute(
        'href',
        '/settings/koppelingen/mollie',
    );
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'rekeningschema-debiteuren-congressus');
});
