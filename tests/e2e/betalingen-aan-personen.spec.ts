// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { screenshot, signInAsPenningmeester } from './session';

test('the penningmeester records a payment to a member, sees the warning at the monthly limit and removes it', async ({
    page,
}, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);

    await page.goto('/betalingen-aan-personen?jaar=2026');
    await expect(page.getByText('Nog geen betalingen in dit jaar.').first()).toBeVisible();
    await expect(page.getByText('Maandgrens € 220,00')).toBeVisible();
    await expectNoAxeViolations(page);

    await page.getByRole('button', { name: 'Betaling vastleggen' }).click();
    const dialog = page.getByRole('dialog');
    await dialog.getByRole('combobox', { name: 'Lid' }).click();
    await page.getByRole('option', { name: 'Sam Proef' }).click();
    await dialog.getByLabel('Datum').fill('2026-10-01');
    await dialog.getByRole('textbox', { name: 'Bedrag' }).fill('250');
    await dialog.getByLabel('Eerste maand').fill('2026-09');
    await expectNoAxeViolations(page);
    await dialog.getByRole('button', { name: 'Opslaan' }).click();
    await expect(dialog).toBeHidden();

    // The server counts the month and names the limit; the page shows its verdict.
    const person = page.getByRole('tabpanel', { name: 'Jaaroverzicht' }).getByRole('row', { name: /Sam Proef/ });
    await expect(person).toContainText('€ 250,00');
    await expect(person).toContainText('Boven de maandgrens');
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'betalingen-aan-personen');

    await page.getByRole('tab', { name: 'Register' }).click();
    const register = page.getByRole('tabpanel', { name: 'Register' });
    await expect(register.getByRole('row', { name: /Sam Proef/ })).toContainText('€ 250,00');
    await expectNoAxeViolations(page);

    await page.getByRole('tab', { name: 'Jaaroverzicht' }).click();
    await person.getByRole('link', { name: 'Sam Proef' }).click();
    await expect(page.getByRole('heading', { level: 1, name: 'Sam Proef' })).toBeVisible();
    await expect(page.getByText('Boven de maandgrens in september.')).toBeVisible();
    await expect(page.getByRole('button', { name: /^Boven een grens kan de hele vergoeding loon zijn/ })).toBeVisible();
    await expect(page.getByRole('row', { name: /september/ })).toContainText('€ 250,00');
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'betalingen-aan-personen-persoon');

    await page.goto('/betalingen-aan-personen?jaar=2026');
    await page.getByRole('tab', { name: 'Register' }).click();
    await page.getByRole('button', { name: 'Acties voor Sam Proef' }).click();
    await page.getByRole('menuitem', { name: 'Betaling verwijderen' }).click();
    await page.getByRole('dialog').getByRole('button', { name: 'Betaling verwijderen' }).click();
    await expect(page.getByText('Nog geen betalingen in dit jaar.').first()).toBeVisible();
});
