// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { answered, clickThrough } from './session';
import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { site } from './hosts';
import { chooseLanguage } from './language-menu';

test('the landing page is Dutch by default and switches to English with the keyboard', async ({ page }) => {
    await page.goto(site('/'));
    await expect(page.locator('html')).toHaveAttribute('lang', 'nl');
    await expect(page.getByText('Gratis boekhouding voor verenigingen met commissies.')).toBeVisible();
    await expectNoAxeViolations(page);

    // The switch names the current language in that language, and so does every option.
    const trigger = page.locator('header').getByRole('button', { name: 'Taal kiezen, Nederlands' });
    await expect(trigger).toHaveText('Nederlands');
    await trigger.focus();
    await page.keyboard.press('Enter');
    const dutch = page.getByRole('menuitemradio', { name: 'Nederlands' });
    await expect(dutch).toHaveAttribute('aria-checked', 'true');
    await expect(dutch).toHaveAttribute('lang', 'nl');
    await expect(page.getByRole('menuitemradio', { name: 'English' })).toHaveAttribute('lang', 'en');
    await expectNoAxeViolations(page);
    await page.keyboard.press('ArrowDown');
    await expect(page.getByRole('menuitemradio', { name: 'English' })).toBeFocused();
    const answer0 = answered(page);
    await page.keyboard.press('Enter');
    await answer0;

    await expect(page.locator('html')).toHaveAttribute('lang', 'en');
    await expect(page.getByText('Free bookkeeping for associations with committees.')).toBeVisible();
    await expect(page).toHaveTitle('OpenCash: free bookkeeping for associations');
    await expect(page.locator('header').getByRole('button', { name: 'Choose language, English' })).toBeFocused();
    await expectNoAxeViolations(page);

    await page.reload();
    await expect(page.locator('html')).toHaveAttribute('lang', 'en');
});

test('the error page follows the language', async ({ page }) => {
    await page.goto('/missing');
    await expect(page.getByRole('heading', { level: 1, name: 'Fout 404' })).toBeVisible();
    await expect(page.getByText('Deze pagina bestaat niet. Controleer het adres.')).toBeVisible();
    await expectNoAxeViolations(page);

    await chooseLanguage(page, 'English');
    await expect(page.getByRole('heading', { level: 1, name: 'Error 404' })).toBeVisible();
    await expectNoAxeViolations(page);
});

test('a refused language shows the server message in the page language', async ({ page }) => {
    // The menu offers only the languages there are, so the request is changed on its way out.
    await page.route('**/language', (route) => route.continue({ postData: JSON.stringify({ locale: 'de' }) }));
    await page.goto(site('/'));
    await page.locator('header').getByRole('button', { name: 'Taal kiezen, Nederlands' }).click();
    await clickThrough(page.getByRole('menuitemradio', { name: 'English' }));
    await expect(page.locator('header').getByRole('alert')).toHaveText('Kies Nederlands of English.');
    await expect(page.locator('html')).toHaveAttribute('lang', 'nl');
    await expectNoAxeViolations(page);
});

test('Mijn account › Weergave chooses the language from the same list', async ({ page }) => {
    await page.goto('/_fixtures/account/weergave');
    const group = page.getByRole('radiogroup', { name: 'Taal' });
    await expect(group.getByRole('radio', { name: 'Nederlands' })).toBeChecked();
    await clickThrough(group.getByRole('radio', { name: 'English' }));
    await expect(page.locator('html')).toHaveAttribute('lang', 'en');
    await expect(
        page.getByRole('radiogroup', { name: 'Language' }).getByRole('radio', { name: 'English' }),
    ).toBeChecked();
    await expectNoAxeViolations(page);
});

test('the language switch lights up under the pointer on the muted signup frame too', async ({ page }) => {
    await page.goto('/aanmelden');
    const trigger = page.getByRole('button', { name: 'Taal kiezen, Nederlands' });
    const fill = () => trigger.evaluate((element) => getComputedStyle(element).backgroundColor);
    const resting = await fill();
    await trigger.hover();
    await expect.poll(fill).not.toBe(resting);
});
