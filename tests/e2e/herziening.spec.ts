// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { expectPopoverClosed } from './popover';
import { clickThrough, screenshot, signInAsPenningmeester } from './session';

test('the penningmeester sets the deduction ratio of the herziening with a reason', async ({ page }, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);

    await page.getByRole('link', { name: 'Instellingen' }).click();
    await page.getByRole('link', { name: 'Btw en vpb' }).click();
    await page.getByRole('button', { name: 'Wijzigen' }).click();
    await page.getByRole('button', { name: 'Ingangsdatum' }).click();
    await page.locator('[data-today]').getByRole('button').click();
    await page.getByRole('radio', { name: 'Btw-plichtig', exact: true }).click();
    await clickThrough(page.getByRole('button', { name: 'Status vastleggen' }));
    // Exact: before the save, the history's "Niet btw-plichtig" also holds the words.
    await expect(page.getByRole('dialog', { name: 'Btw-status' })).toBeHidden();
    await expect(page.getByText('Btw-plichtig', { exact: true })).toBeVisible();

    await page.getByRole('link', { name: 'Boekingen' }).click();
    await page.getByRole('link', { name: 'Beginbalans', exact: true }).click();
    await page.getByRole('textbox', { name: /Beginsaldo 0100 / }).fill('1.500');
    await page.getByRole('textbox', { name: /Beginsaldo 0500 / }).fill('1.500');
    await page.getByRole('button', { name: 'Boeken' }).click();
    await page.getByRole('button', { name: /^Activum maken van / }).click();
    const dialog = page.getByRole('dialog');
    await dialog.getByRole('textbox', { name: 'Naam' }).fill('Tapinstallatie');
    // Taken into use two years before the beginbalans, so it is in year 2 of its term.
    const aanschaf = dialog.getByRole('button', { name: 'Aanschaf', exact: true });
    await aanschaf.click();
    for (let month = 0; month < 24; month++) {
        await page.locator('.rdp-button_previous').click();
    }
    await page.locator('[data-day$="-15"] button').click();
    // The calendar hands focus back to its button as it closes; typing on before that loses the
    // kostenplaats the combobox holds.
    await expectPopoverClosed(page, aanschaf);
    await dialog.getByRole('textbox', { name: 'Aanschafprijs' }).fill('1.500');
    await dialog.getByRole('combobox', { name: 'Kostenplaats' }).fill('100');
    await page.getByRole('option', { name: /^100 Algemeen/ }).click();
    await dialog.getByRole('spinbutton', { name: 'Levensduur in jaren' }).fill('5');
    await dialog.getByRole('textbox', { name: 'Btw op de aankoop' }).fill('315');
    await dialog.getByRole('textbox', { name: 'Waarvan afgetrokken' }).fill('315');
    await clickThrough(dialog.getByRole('button', { name: 'Activum maken' }));
    await expect(page.getByText('1 activum')).toBeVisible();

    await page.goto('/rapporten/herziening');
    await expect(page.getByRole('heading', { level: 2, name: 'Pro rata op de omzet' })).toBeVisible();
    await expect(page.getByText('Nog niet vastgesteld')).toBeVisible();
    await expectNoAxeViolations(page);

    await page.getByRole('button', { name: 'Pro rata op de omzet vaststellen' }).click();
    const ratio = page.getByRole('dialog');
    await ratio.getByRole('spinbutton', { name: 'Aftrekrecht (%)' }).fill('80');
    await clickThrough(ratio.getByRole('button', { name: 'Opslaan' }));
    await expect(ratio.getByText('Geef een reden: het percentage wijkt af van het voorstel.')).toBeVisible();
    await expectNoAxeViolations(page);
    await ratio.getByRole('textbox', { name: 'Reden' }).fill('Een vijfde van de omzet is vrijgesteld.');
    await clickThrough(ratio.getByRole('button', { name: 'Opslaan' }));
    await expect(ratio).toHaveCount(0);
    await expect(page.getByText('Vastgesteld: 80%')).toBeVisible();
    await expect(page.getByText('Een vijfde van de omzet is vrijgesteld.')).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'herziening');
});
