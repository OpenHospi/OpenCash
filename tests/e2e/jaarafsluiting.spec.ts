// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { screenshot, signInAsPenningmeester } from './session';

test('the penningmeester ticks the year-end checklist and sets the term of the jaarstukken', async ({
    page,
}, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);

    await page.getByRole('link', { name: 'Jaarafsluiting' }).click();
    await expect(page.getByRole('heading', { level: 1, name: 'Jaarafsluiting 2026-2027' })).toBeVisible();
    await expect(page.getByText('Jaarstukken uiterlijk 29 feb 2028 op de ALV')).toBeVisible();
    await expect(page.getByText('0 in Te verwerken')).toBeVisible();
    await expectNoAxeViolations(page);

    const kas = page.getByRole('checkbox', { name: 'Kas geteld' });
    await kas.click();
    await expect(kas).toBeChecked();
    await page.reload();
    await expect(page.getByRole('checkbox', { name: 'Kas geteld' })).toBeChecked();

    await page.getByRole('button', { name: 'Termijn' }).click();
    const dialog = page.getByRole('dialog');
    await dialog.getByRole('spinbutton', { name: 'Maanden na het boekjaar volgens de statuten' }).fill('4');
    await dialog.getByRole('button', { name: 'Opslaan' }).click();
    await expect(dialog).toHaveCount(0);
    await expect(page.getByText('Jaarstukken uiterlijk 31 dec 2027 op de ALV')).toBeVisible();

    await page.getByRole('button', { name: 'Boekjaar afsluiten' }).click();
    const close = page.getByRole('alertdialog');
    await expect(close.getByRole('textbox', { name: '4 punten staan nog open. Waarom toch afsluiten?' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'jaarafsluiting-afsluiten');
    await close.getByRole('button', { name: 'Annuleren' }).click();
    await expect(close).toHaveCount(0);
    await screenshot(page, testInfo, 'jaarafsluiting');

    await page.getByRole('button', { name: 'Exporteren' }).click();
    const download = page.waitForEvent('download');
    await page.getByRole('menuitem', { name: 'PDF' }).click();
    expect((await download).suggestedFilename()).toBe('Jaarstukken 2026-2027.pdf');

    // The open points only warn: with a reason the boekjaar closes.
    await page.getByRole('button', { name: 'Boekjaar afsluiten' }).click();
    await close
        .getByRole('textbox', { name: '4 punten staan nog open. Waarom toch afsluiten?' })
        .fill('Synthetisch: de kascommissie telt de kas in januari');
    await close.getByRole('button', { name: 'Boekjaar afsluiten' }).click();
    await expect(close).toHaveCount(0);
    await expect(page.getByRole('button', { name: 'Boekjaar afsluiten' })).toHaveCount(0);

    // A booking dated in the closed boekjaar is refused, with the message under Datum.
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
    await page.getByLabel('Omschrijving').fill('Synthetisch: na de afsluiting');
    await page.getByRole('button', { name: 'Boeken' }).click();
    const date = page.getByRole('button', { name: 'Datum' });
    await expect(date).toHaveAttribute('aria-invalid', 'true');
    await expect(date).toHaveAccessibleDescription('Deze datum valt niet in een open boekjaar.');
    await expect(
        page.getByRole('alert').filter({ hasText: 'Deze datum valt niet in een open boekjaar.' }),
    ).toBeVisible();
    await expectNoAxeViolations(page);
});
