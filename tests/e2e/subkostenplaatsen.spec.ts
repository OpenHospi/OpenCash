// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { clickThrough, screenshot, signInAsPenningmeester } from './session';

test('the penningmeester turns subkostenplaatsen on and adds, renames and deactivates one', async ({
    page,
}, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);

    await page.getByRole('link', { name: 'Instellingen' }).click();
    // The sidebar has a Kostenplaatsen report too; this is the settings section.
    await clickThrough(
        page.getByRole('navigation', { name: 'Onderdelen' }).getByRole('link', { name: 'Kostenplaatsen' }),
    );
    await expect(page.getByRole('heading', { level: 2, name: 'Kostenplaatsen' })).toBeVisible();
    await expect(page.getByRole('rowheader', { name: /Algemeen/ })).toBeVisible();
    await expectNoAxeViolations(page);

    const layer = page.getByRole('switch', { name: 'Subkostenplaatsen' });
    await expect(layer).not.toBeChecked();
    await clickThrough(layer);
    await expect(layer).toBeChecked();

    await page.getByRole('button', { name: 'Subkostenplaats toevoegen' }).click();
    await page.getByRole('dialog').getByLabel('Naam', { exact: true }).fill('Borrel november');
    await clickThrough(page.getByRole('button', { name: 'Opslaan' }));
    await expect(page.getByRole('rowheader', { name: 'Borrel november' })).toBeVisible();
    await expect(page.getByRole('cell', { name: '100.01' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'subkostenplaatsen');

    // The same name again under the same kostenplaats is refused, whatever its case.
    await page.getByRole('button', { name: 'Subkostenplaats toevoegen' }).click();
    await page.getByRole('dialog').getByLabel('Naam', { exact: true }).fill('borrel NOVEMBER');
    await clickThrough(page.getByRole('button', { name: 'Opslaan' }));
    await expect(page.getByText('Deze kostenplaats heeft al een subkostenplaats met deze naam.')).toBeVisible();
    await expectNoAxeViolations(page);
    await page.getByRole('button', { name: 'Annuleren' }).click();

    await page.getByRole('button', { name: 'Acties voor Borrel november' }).click();
    await page.getByRole('menuitem', { name: 'Hernoemen' }).click();
    await page.getByRole('dialog').getByLabel('Naam', { exact: true }).fill('Borrel kerst');
    await clickThrough(page.getByRole('button', { name: 'Opslaan' }));
    await expect(page.getByRole('rowheader', { name: 'Borrel kerst' })).toBeVisible();

    await page.getByRole('button', { name: 'Acties voor Borrel kerst' }).click();
    await clickThrough(page.getByRole('menuitem', { name: 'Deactiveren' }));
    await expect(page.getByRole('rowheader', { name: 'Borrel kerst Inactief' })).toBeVisible();
    await expectNoAxeViolations(page);
});
