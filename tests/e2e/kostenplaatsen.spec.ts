// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { clickThrough, screenshot, signInAsPenningmeester } from './session';

test('the penningmeester names a group and adds, changes and removes kostenplaatsen', async ({ page }, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);

    await page.getByRole('link', { name: 'Instellingen' }).click();
    // The sidebar has a Kostenplaatsen report too; this is the settings section.
    await clickThrough(
        page.getByRole('navigation', { name: 'Onderdelen' }).getByRole('link', { name: 'Kostenplaatsen' }),
    );
    await expect(page.getByRole('heading', { level: 2, name: 'Kostenplaatsen' })).toBeVisible();

    await page.getByLabel('Naam groep 200 – 299').fill('Activiteiten');
    const saved = page.waitForResponse((response) => response.url().endsWith('/settings/kostenplaatsen'));
    await page.getByRole('button', { name: 'Opslaan' }).click();
    await saved;

    // The group proposes its next free ten; the number may change before saving.
    await page.getByRole('button', { name: 'Kostenplaats toevoegen' }).click();
    const dialog = page.getByRole('dialog');
    await dialog.getByLabel('Naam', { exact: true }).fill('Borrel');
    await expect(dialog.getByRole('combobox', { name: 'Groep' })).toContainText('200 Activiteiten');
    await expect(dialog.getByLabel('Nummer')).toHaveValue('210');
    await expectNoAxeViolations(page);
    await clickThrough(dialog.getByRole('button', { name: 'Opslaan' }));
    await expect(page.getByRole('rowheader', { name: 'Borrel' })).toBeVisible();

    await page.getByRole('button', { name: 'Kostenplaats toevoegen' }).click();
    await dialog.getByLabel('Naam', { exact: true }).fill('Bar');
    await expect(dialog.getByLabel('Nummer')).toHaveValue('220');
    await dialog.getByLabel('Nummer').fill('210');
    await clickThrough(dialog.getByRole('button', { name: 'Opslaan' }));
    await expect(dialog.getByText('Dit nummer is al in gebruik.')).toBeVisible();
    await dialog.getByLabel('Nummer').fill('230');
    await clickThrough(dialog.getByRole('button', { name: 'Opslaan' }));
    await expect(page.getByRole('rowheader', { name: 'Bar' })).toBeVisible();
    await expect(page.getByRole('cell', { name: '230' })).toBeVisible();

    await page.getByRole('button', { name: 'Acties voor Borrel' }).click();
    await page.getByRole('menuitem', { name: 'Nummer wijzigen' }).click();
    await dialog.getByLabel('Nummer').fill('310');
    await clickThrough(dialog.getByRole('button', { name: 'Opslaan' }));
    await expect(page.getByRole('cell', { name: '310' })).toBeVisible();

    await page.getByRole('button', { name: 'Acties voor Borrel' }).click();
    await clickThrough(page.getByRole('menuitem', { name: 'Markeren als commissie' }));
    await expect(page.getByRole('rowheader', { name: 'Borrel Commissie' })).toBeVisible();

    // A kostenplaats owns a kas or bank account of the vereniging, and lets it go again.
    await page.getByRole('button', { name: 'Acties voor Borrel' }).click();
    await page.getByRole('menuitem', { name: 'Eigen rekeningen' }).click();
    await expect(dialog.getByRole('checkbox')).toHaveCount(3);
    await dialog.getByRole('checkbox', { name: '1000 Kas' }).check();
    await expectNoAxeViolations(page);
    await clickThrough(dialog.getByRole('button', { name: 'Opslaan' }));
    await expect(page.getByRole('rowheader', { name: 'Borrel Commissie 1000 Kas' })).toBeVisible();
    await page.getByRole('button', { name: 'Acties voor Bar' }).click();
    await page.getByRole('menuitem', { name: 'Eigen rekeningen' }).click();
    await expect(dialog.getByRole('checkbox', { name: '1000 Kas' })).toHaveCount(0);
    await page.keyboard.press('Escape');

    await page.getByRole('button', { name: 'Acties voor Borrel' }).click();
    await clickThrough(page.getByRole('menuitem', { name: 'Deactiveren' }));
    await expect(page.getByRole('rowheader', { name: 'Borrel Commissie Inactief' })).toBeVisible();
    // The menu names what each action does to the row as it stands now.
    await page.getByRole('button', { name: 'Acties voor Borrel' }).click();
    await expect(page.getByRole('menuitem', { name: 'Activeren' })).toBeVisible();
    await expect(page.getByRole('menuitem', { name: 'Geen commissie meer' })).toBeVisible();
    // An Escape pressed before the open menu takes focus does not reach it.
    await expect(page.getByRole('menu')).toBeFocused();
    await page.keyboard.press('Escape');
    await expect(page.getByRole('menu')).toHaveCount(0);
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'kostenplaatsen');

    await page.getByRole('button', { name: 'Acties voor Bar' }).click();
    await clickThrough(page.getByRole('menuitem', { name: 'Verwijderen' }));
    await expect(page.getByRole('rowheader', { name: 'Bar' })).toHaveCount(0);

    // Algemeen stays: it can be neither removed nor made inactive.
    await page.getByRole('button', { name: 'Acties voor Algemeen' }).click();
    await expect(page.getByRole('menuitem', { name: 'Verwijderen' })).toBeDisabled();
    await expect(page.getByRole('menuitem', { name: 'Deactiveren' })).toBeDisabled();
    await page.keyboard.press('Escape');
    await expect(page.getByRole('menu')).toHaveCount(0);

    await page.getByRole('button', { name: 'Acties voor Borrel' }).click();
    await page.getByRole('menuitem', { name: 'Eigen rekeningen' }).click();
    await dialog.getByRole('checkbox', { name: '1000 Kas' }).uncheck();
    await clickThrough(dialog.getByRole('button', { name: 'Opslaan' }));
    await expect(page.getByRole('rowheader', { name: 'Borrel Commissie Inactief', exact: true })).toBeVisible();
});
