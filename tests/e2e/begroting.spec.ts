// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { clickThrough, screenshot, signInAsPenningmeester } from './session';

test('the penningmeester enters, adopts and revises the begroting and reads it against the realisatie', async ({
    page,
}, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);

    await page.goto('/settings/begroting');
    await expect(page.getByText('Nog geen begroting')).toBeVisible();
    await expectNoAxeViolations(page);
    await page.getByRole('button', { name: 'Nieuwe versie' }).click();
    const dialog = page.getByRole('dialog');
    await expect(dialog.getByLabel('Naam')).toHaveValue('Begroting');
    await clickThrough(dialog.getByRole('button', { name: 'Opslaan' }));
    await expect(page.getByRole('combobox', { name: 'Versie' })).toContainText('Begroting (voorlopig)');

    const lasten = page.getByLabel('Begrote lasten Algemeen');
    await lasten.fill('100');
    await page.getByLabel('Begrote lasten Onvoorzien').fill('25');
    // A planned toevoeging goes to a bestemmingsreserve; the algemene reserve takes what is left.
    const reserves = page.getByRole('table', { name: 'Reserveringen' });
    await expect(reserves.getByRole('row', { name: /0500/ })).toHaveCount(0);
    await page.getByLabel('Toevoeging aan Bestemmingsreserve lustrum').fill('1500');
    const saved = page.waitForResponse((response) => response.url().includes('/settings/begroting'));
    await page.getByRole('button', { name: 'Opslaan' }).first().click();
    await saved;
    // The saldo is the server's.
    await expect(page.getByRole('row', { name: /100 Algemeen/ })).toContainText('-€ 100,00');
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'begroting');

    // The threshold is 80% by default; the booking form notes, without blocking, a booking that passes it.
    await expect(page.getByLabel('Waarschuwen vanaf')).toHaveValue('80');
    await page.goto('/boekingen/nieuw');
    const category = page.getByRole('combobox', { name: /Categorie/ }).first();
    await category.fill('4010');
    await page.getByRole('option', { name: /4010/ }).click();
    const amount = page.getByRole('textbox', { name: /Bedrag/ }).first();
    await amount.fill('99');
    await expect(page.getByText('100 Algemeen komt met deze boeking over de waarschuwingsgrens.')).toBeVisible();
    await amount.fill('150');
    await expect(page.getByText('100 Algemeen gaat met deze boeking over budget.')).toBeVisible();
    await expect(page.getByRole('button', { name: 'Boeken' })).toBeEnabled();
    await expectNoAxeViolations(page);
    await page.goto('/settings/begroting');

    await page.getByRole('button', { name: 'Vaststellen' }).click();
    const adopt = page.getByRole('dialog');
    await adopt.getByRole('button', { name: 'Datum ALV-besluit' }).click();
    await page.getByRole('grid').getByRole('button', { name: /15/ }).first().click();
    await clickThrough(adopt.getByRole('button', { name: 'Vaststellen' }));
    await expect(page.getByText(/^Vastgesteld door de ALV op/)).toBeVisible();
    await expect(page.getByLabel('Begrote lasten Algemeen')).toHaveCount(0);

    await page.getByRole('button', { name: 'Nieuwe versie' }).click();
    await page.getByRole('dialog').getByLabel('Naam').fill('Herbegroting');
    await clickThrough(page.getByRole('dialog').getByRole('button', { name: 'Opslaan' }));
    await expect(page.getByLabel('Begrote lasten Algemeen')).toHaveValue('100,00');
    await expect(page.getByLabel('Toevoeging aan Bestemmingsreserve lustrum')).toHaveValue('1.500,00');
    // The version select shows the adopted Begroting again, with its figures and without inputs.
    await page.getByRole('combobox', { name: 'Versie' }).click();
    await clickThrough(page.getByRole('option', { name: 'Begroting', exact: true }));
    await expect(page).toHaveURL(/versie=\d+/);
    await expect(page.getByLabel('Begrote lasten Algemeen')).toHaveCount(0);
    await expect(page.getByRole('row', { name: /100 Algemeen/ })).toContainText('-€ 100,00');

    await page.goto('/rapporten/kostenplaatsen');
    const table = page.getByRole('table', { name: /^Begroting / });
    await expect(table.getByRole('columnheader', { name: 'Herbegroting', exact: true })).toBeVisible();
    await expect(table.getByRole('row', { name: /^Onvoorzien/ })).toContainText('€ 25,00');
    await expect(
        page.getByRole('table', { name: 'Reserveringen' }).getByRole('row', {
            name: /Toevoeging aan Bestemmingsreserve lustrum/,
        }),
    ).toContainText('€ 1.500,00');
    await page.getByRole('combobox', { name: 'Versie' }).click();
    await clickThrough(page.getByRole('option', { name: 'Begroting naast herbegroting' }));
    await expect(page).toHaveURL(/versie=vergelijken/);
    await expect(table.getByRole('columnheader', { name: 'Begroting', exact: true })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'begroting-rapport');
});
