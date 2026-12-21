// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { answered, clickThrough, screenshot, signInAsPenningmeester } from './session';

test('the penningmeester adds a sponsor and books what it owes on its name', async ({ page }, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);

    await page.goto('/relaties');
    await expect(page.getByRole('heading', { level: 1, name: 'Relaties' })).toBeVisible();
    await expectNoAxeViolations(page);
    await page.getByRole('button', { name: 'Relatie toevoegen' }).click();
    const dialog = page.getByRole('dialog');
    await dialog.getByRole('textbox', { name: 'Naam' }).fill('Sponsor Fietsenmaker');
    await dialog.getByRole('combobox', { name: 'Soort' }).click();
    await page.getByRole('option', { name: 'Sponsor' }).click();
    await expectNoAxeViolations(page);
    await clickThrough(dialog.getByRole('button', { name: 'Relatie toevoegen' }));
    await expect(page.getByRole('heading', { level: 1, name: 'Sponsor Fietsenmaker' })).toBeVisible();
    await expectNoAxeViolations(page);

    await page.goto('/boekingen/nieuw');
    await page.getByRole('tab', { name: 'Memoriaal' }).click();
    const accounts = page.getByRole('combobox', { name: /Rekening/ });
    await accounts.nth(0).fill('1200');
    await page.getByRole('option', { name: /1200/ }).click();
    await page.getByRole('combobox', { name: 'Relatie' }).fill('Fiets');
    await page.getByRole('option', { name: 'Sponsor Fietsenmaker' }).click();
    await accounts.nth(1).fill('8200');
    await page.getByRole('option', { name: /8200/ }).click();
    await page.getByRole('textbox', { name: /Debet/ }).first().fill('500');
    await page
        .getByRole('textbox', { name: /Credit/ })
        .nth(1)
        .fill('500');
    await page.getByLabel('Omschrijving').fill('Sponsorcontract');
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'relatie-boeken');
    await clickThrough(page.getByRole('button', { name: 'Boeken' }));
    await expect(page.getByRole('cell', { name: /Sponsorcontract/ })).toBeVisible();

    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto('/relaties');
    const search = page.getByRole('searchbox', { name: 'Relaties zoeken' });
    const searched = answered(page);
    await search.fill('fiets');
    await searched;
    await expect(page).toHaveURL(/zoek=fiets/);
    await page.getByRole('button', { name: 'Openstaand' }).click();
    await clickThrough(page.getByRole('option', { name: /Te ontvangen/ }));
    await expect(page).toHaveURL(/openstaand%5B%5D=te-ontvangen/);
    await page.keyboard.press('Escape');
    await page.reload();
    await expect(page.getByRole('button', { name: /Openstaand.*Te ontvangen/ })).toBeVisible();
    await expect(search).toHaveValue('fiets');
    const row = page.getByRole('row', { name: /Sponsor Fietsenmaker/ });
    await expect(row.getByRole('cell', { name: '€ 500,00' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'relaties');
    await page.getByRole('button', { name: 'Soort', exact: true }).click();
    await clickThrough(page.getByRole('option', { name: /Lid/ }));
    await expect(page.getByText('Geen resultaten')).toBeVisible();
    await page.keyboard.press('Escape');
    await clickThrough(page.getByRole('button', { name: 'Wis filters' }));
    await expect(page).toHaveURL(/\/relaties$/);
    await page.getByRole('button', { name: 'Sorteren op te ontvangen' }).click();
    await clickThrough(page.getByRole('menuitem', { name: 'Aflopend' }));
    await expect(page).toHaveURL(/sort=te-ontvangen&dir=desc/);
    await expect(row).toBeVisible();
    await page.setViewportSize({ width: 390, height: 844 });
    await expectNoAxeViolations(page);
    await page.setViewportSize({ width: 1440, height: 900 });
    await row.getByRole('link', { name: 'Sponsor Fietsenmaker' }).focus();
    const answer6 = answered(page);
    await page.keyboard.press('Enter');
    await answer6;
    await expect(page.getByRole('link', { name: 'Sponsorcontract' })).toBeVisible();
    await page.goBack();
    // A click beside the name, on the amounts, opens the relatie too.
    const box = await row.boundingBox();
    const answer7 = answered(row.page());
    await row.click({ position: { x: (box?.width ?? 0) - 20, y: (box?.height ?? 0) / 2 } });
    await answer7;
    await expect(page.getByRole('heading', { level: 1, name: 'Sponsor Fietsenmaker' })).toBeVisible();
    await expect(page.getByRole('row', { name: /Totaal/ })).toBeVisible();
    await expectNoAxeViolations(page);
    await page.getByRole('button', { name: 'Boekjaar', exact: true }).click();
    const filtered = answered(page);
    await page.getByRole('option', { name: /^20/ }).first().click();
    await page.keyboard.press('Escape');
    await filtered;
    await expect(page).toHaveURL(/boekjaar%5B%5D=/);
    await expect(page.getByRole('link', { name: 'Sponsorcontract' })).toBeVisible();
    await page.setViewportSize({ width: 390, height: 844 });
    await expectNoAxeViolations(page);
    await page.setViewportSize({ width: 1440, height: 900 });
    await screenshot(page, testInfo, 'relatie');

    await page.goto('/rapporten/openstaande-posten');
    await expect(page.getByRole('heading', { level: 1, name: 'Openstaande posten' })).toBeVisible();
    const open = page.getByRole('row', { name: /Sponsor Fietsenmaker/ });
    await expect(open.getByRole('cell', { name: '€ 500,00' })).toBeVisible();
    await expect(page.getByRole('row', { name: /Totaal/ }).getByRole('cell', { name: '€ 500,00' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'openstaande-posten');
});
