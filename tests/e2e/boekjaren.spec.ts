// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { screenshot, signInAsPenningmeester } from './session';

test('the penningmeester opens the next boekjaar, closes and reopens one', async ({ page }, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);

    await page.getByRole('link', { name: 'Instellingen' }).click();
    await page.getByRole('link', { name: 'Boekjaren' }).click();
    const rows = page.getByRole('table', { name: 'Boekjaren' }).locator('tbody tr');
    await expect(rows).toHaveCount(1);
    await expectNoAxeViolations(page);

    await page.getByRole('button', { name: 'Volgend boekjaar openen' }).click();
    const dialog = page.getByRole('dialog');
    await dialog.getByRole('checkbox', { name: 'Overgangsjaar na een statutenwijziging' }).click();
    await expect(dialog.getByRole('button', { name: 'Laatste dag' })).toBeVisible();
    await expectNoAxeViolations(page);
    await dialog.getByRole('checkbox', { name: 'Overgangsjaar na een statutenwijziging' }).click();
    await dialog.getByRole('button', { name: 'Volgend boekjaar openen' }).click();
    await expect(rows).toHaveCount(2);

    // The year-end points are not ticked, so closing asks a reason first.
    const close = async () => {
        await page
            .getByRole('button', { name: /afsluiten\?$/ })
            .last()
            .click();
        const closing = page.getByRole('alertdialog');
        await closing.getByRole('button', { name: 'Afsluiten' }).click();
        await expect(closing.getByText('5 punten staan nog open. Geef een reden om toch af te sluiten.')).toBeVisible();
        await expectNoAxeViolations(page);
        await closing.getByLabel('Reden').fill('Synthetisch: de kas wordt in januari geteld');
        await closing.getByRole('button', { name: 'Afsluiten' }).click();
        await expect(closing).toHaveCount(0);
    };
    await close();
    await expect(page.getByText('Afgesloten')).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'boekjaren');

    await page.getByRole('button', { name: /heropenen$/ }).click();
    await page.getByRole('dialog').getByLabel('Reden').fill('Een late bon van de penningmeester');
    await expectNoAxeViolations(page);
    await page.getByRole('dialog').getByRole('button', { name: 'Heropenen' }).click();
    await expect(page.getByText('Afgesloten')).toHaveCount(0);

    await close();
    // An ALV within the boekjaar is refused: the ALV adopts the jaarstukken after it.
    await page.getByRole('button', { name: /vaststellen$/ }).click();
    const adopt = page.getByRole('dialog');
    await adopt.getByRole('button', { name: 'Datum ALV' }).click();
    await page.locator('[data-today]').getByRole('button').click();
    await adopt.getByRole('button', { name: 'Vaststellen' }).click();
    await expect(adopt.getByText('Kies de datum van de ALV, na het einde van het boekjaar.')).toBeVisible();
    await expectNoAxeViolations(page);
});
