// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { screenshot, signInAsPenningmeester } from './session';

test('the penningmeester reads the chart of accounts on its RGS codes', async ({ page }, testInfo) => {
    test.setTimeout(120_000);
    await signInAsPenningmeester(page, testInfo);

    await page.getByRole('link', { name: 'Instellingen' }).click();
    await page.getByRole('navigation', { name: 'Onderdelen' }).getByRole('link', { name: 'Rekeningschema' }).click();
    await expect(page.getByRole('heading', { level: 2, name: 'Rekeningschema' })).toBeVisible();
    const lustrum = page.getByRole('row', { name: /0510 Bestemmingsreserve lustrum/ });
    await expect(lustrum).toContainText('BEivBerBer');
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

    // 1120 Depositorekening is off by default; the switch turns it on.
    const deposito = page.getByRole('switch', { name: /^1120 .* aan$/ });
    await expect(deposito).not.toBeChecked();
    await deposito.click();
    await expect(deposito).toBeChecked();

    await page.getByRole('button', { name: 'Rekening toevoegen' }).click();
    const dialog = page.getByRole('dialog', { name: 'Rekening toevoegen' });
    const code = dialog.getByRole('combobox', { name: 'RGS-code' });
    await code.fill('WBedAlkOal');
    await page.getByRole('option', { name: 'WBedAlkOal', exact: true }).click();
    await dialog.getByLabel('Nummer').fill('1990');
    await dialog.getByLabel('Naam', { exact: true }).fill('Kosten kascommissie');
    await dialog.getByRole('button', { name: 'Opslaan' }).click();
    // A first digit off the side of the code warns, and the penningmeester may keep it.
    await expect(dialog.getByText('Het eerste cijfer past niet bij de RGS-code')).toBeVisible();
    await expectNoAxeViolations(page);
    await dialog.getByRole('checkbox', { name: 'Toch dit nummer gebruiken' }).click();
    await dialog.getByRole('button', { name: 'Opslaan' }).click();
    await expect(dialog).toBeHidden();
    await expect(page.getByRole('row', { name: /1990 Kosten kascommissie/ })).toContainText('WBedAlkOal');

    await page.getByRole('button', { name: 'Acties voor 1990 Kosten kascommissie' }).click();
    await page.getByRole('menuitem', { name: 'Wijzigen' }).click();
    const edit = page.getByRole('dialog', { name: '1990 Kosten kascommissie wijzigen' });
    await edit.getByLabel('Nummer').fill('4990');
    await edit.getByLabel('Naam in het Engels').fill('Audit committee costs');
    await edit.getByRole('button', { name: 'Opslaan' }).click();
    await expect(edit).toBeHidden();
    await expect(page.getByRole('row', { name: /4990 Kosten kascommissie/ })).toBeVisible();

    await page.getByRole('button', { name: 'Langer maken' }).click();
    const length = page.getByRole('dialog', { name: 'Rekeningnummers langer maken' });
    await length.getByRole('button', { name: 'Langer maken' }).click();
    await expect(length).toBeHidden();
    await expect(page.getByText('5 cijfers')).toBeVisible();
    await expect(page.getByRole('row', { name: /49900 Kosten kascommissie/ })).toBeVisible();
    await expectNoAxeViolations(page);
});

test('the penningmeester chooses a code for each account a later RGS release leaves open', async ({ page }) => {
    await page.goto('/_fixtures/rekeningschema');
    await expect(page.getByText('RGS 3.10 staat klaar')).toBeVisible();

    const split = page.getByRole('combobox', { name: '4200 Huur verenigingsruimte (nu WBedHuiBeh)' });
    await split.click();
    await expect(page.getByRole('option')).toHaveCount(2);
    await page.getByRole('option', { name: 'WBedHuiLee' }).click();
    await expect(split).toHaveValue('WBedHuiLee');

    const unmapped = page.getByRole('combobox', { name: '4290 Overige huisvestingskosten (nu WBedHuiOhvOhv)' });
    await unmapped.fill('WBedHuiOnt');
    await page.getByRole('option', { name: 'WBedHuiOnt', exact: true }).click();
    await expect(unmapped).toHaveValue('WBedHuiOnt');
    await expectNoAxeViolations(page);
    await expect(page.getByRole('button', { name: 'Overstap bevestigen' })).toBeEnabled();

    await page.goto('/_fixtures/rekeningschema?state=bevestigd');
    await expect(page.getByText('Vanaf het volgende boekjaar: RGS 3.10')).toBeVisible();
    await expect(page.getByRole('button', { name: 'Keuze opslaan' })).toBeVisible();

    await page.goto('/_fixtures/rekeningschema?role=bestuur');
    await expect(page.getByText('RGS 3.10 staat klaar')).toBeVisible();
    await expect(page.getByRole('combobox')).toHaveCount(0);
});
