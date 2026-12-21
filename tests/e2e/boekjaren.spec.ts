// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { clickThrough, screenshot, signInAsPenningmeester } from './session';

test('the penningmeester opens the next boekjaar, closes and reopens one', async ({ page }, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);

    await page.getByRole('link', { name: 'Instellingen' }).click();
    await clickThrough(page.getByRole('link', { name: 'Boekjaren' }));
    const rows = page.getByRole('table', { name: 'Boekjaren' }).locator('tbody tr');
    await expect(rows).toHaveCount(1);
    await expectNoAxeViolations(page);

    await page.getByRole('button', { name: 'Volgend boekjaar openen' }).click();
    const dialog = page.getByRole('dialog');
    await dialog.getByRole('checkbox', { name: 'Overgangsjaar na een statutenwijziging' }).click();
    await expect(dialog.getByRole('button', { name: 'Laatste dag' })).toBeVisible();
    await expectNoAxeViolations(page);
    await dialog.getByRole('checkbox', { name: 'Overgangsjaar na een statutenwijziging' }).click();
    await clickThrough(dialog.getByRole('button', { name: 'Volgend boekjaar openen' }));
    await expect(rows).toHaveCount(2);

    // The year-end points are not ticked, so closing asks a reason first.
    const close = async () => {
        await page
            .getByRole('button', { name: /afsluiten\?$/ })
            .last()
            .click();
        const closing = page.getByRole('alertdialog');
        await clickThrough(closing.getByRole('button', { name: 'Afsluiten' }));
        await expect(closing.getByText('5 punten staan nog open. Geef een reden om toch af te sluiten.')).toBeVisible();
        await expectNoAxeViolations(page);
        await closing.getByLabel('Reden').fill('Synthetisch: de kas wordt in januari geteld');
        await clickThrough(closing.getByRole('button', { name: 'Afsluiten' }));
        await expect(closing).toHaveCount(0);
    };
    await close();
    await expect(page.getByText('Afgesloten')).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'boekjaren');

    await page.getByRole('button', { name: /heropenen$/ }).click();
    await page.getByRole('dialog').getByLabel('Reden').fill('Een late bon van de penningmeester');
    await expectNoAxeViolations(page);
    await clickThrough(page.getByRole('dialog').getByRole('button', { name: 'Heropenen' }));
    await expect(page.getByText('Afgesloten')).toHaveCount(0);

    await close();
    // An ALV within the boekjaar is refused: the ALV adopts the jaarstukken after it.
    await page.getByRole('button', { name: /vaststellen$/ }).click();
    const adopt = page.getByRole('dialog');
    await adopt.getByRole('button', { name: 'Datum ALV' }).click();
    await page.locator('[data-today]').getByRole('button').click();
    await clickThrough(adopt.getByRole('button', { name: 'Vaststellen' }));
    await expect(adopt.getByText('Kies de datum van de ALV, na het einde van het boekjaar.')).toBeVisible();
    await expectNoAxeViolations(page);
});

test('one boekjaar holds on every page, a switch keeps the filter and the notice leads back', async ({
    page,
}, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);
    await page.getByRole('link', { name: 'Instellingen' }).click();
    await page.getByRole('link', { name: 'Boekjaren' }).click();
    await page.getByRole('button', { name: 'Volgend boekjaar openen' }).click();
    await clickThrough(page.getByRole('dialog').getByRole('button', { name: 'Volgend boekjaar openen' }));
    await expect(page.getByRole('table', { name: 'Boekjaren' }).locator('tbody tr')).toHaveCount(2);

    await page.goto('/rapporten/saldibalans?rekeningen=debiteuren');
    const menu = page.locator('header').getByRole('button', { name: /^Boekjaar \d{4}-\d{4}$/ });
    const current = (await menu.textContent()) ?? '';
    await menu.click();
    const next = page.getByRole('menuitemradio', { checked: false });
    const label = ((await next.textContent()) ?? '').trim();
    await expectNoAxeViolations(page);
    await clickThrough(next);

    await expect(menu).toHaveText(label);
    await expect(page).toHaveURL(/rekeningen=debiteuren/);
    const notice = page.getByText(`Je bekijkt boekjaar ${label}`);
    await expect(notice).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'boekjaar-gekozen');

    // The choice holds for the session on a page the link did not name it on.
    await clickThrough(page.getByRole('link', { name: 'Boekingen', exact: true }));
    await expect(page.getByRole('heading', { level: 1, name: 'Boekingen' })).toBeVisible();
    await expect(menu).toHaveText(label);
    await expect(notice).toBeVisible();

    await clickThrough(page.getByRole('button', { name: 'Naar het huidige boekjaar' }));
    await expect(menu).toHaveText(current);
    await expect(notice).toHaveCount(0);
});
