// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from './test';

import { expectNoAxeViolations } from './axe';
import { chooseLanguage } from './language-menu';
import { clickThrough, screenshot } from './session';

// The public site's own host.
test.use({ baseURL: process.env.SITE_URL });

test('a guest reads the prices, follows a footnote and opens an answer', async ({ page }, testInfo) => {
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto('/');
    await clickThrough(page.getByRole('banner').getByRole('link', { name: 'Prijzen' }));
    await expect(page).toHaveURL('/prijzen');
    await expect(page).toHaveTitle(/^Prijzen - /);
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('Prijzen');
    await expect(page.getByRole('banner').getByRole('link', { name: 'Prijzen' })).toHaveAttribute(
        'aria-current',
        'page',
    );

    const costs = page.getByRole('table', { name: /kosten van OpenCash per maand/ });
    await expect(costs.getByRole('rowheader', { name: /Totaal/ })).toBeVisible();
    await expect(costs.getByRole('row', { name: /Totaal/ })).toContainText('€ 29,71');
    await expect(costs.getByRole('row', { name: /Google Workspace/ })).toContainText('gesponsord door Google');
    await expect(page.getByRole('link', { name: 'Prijzen van Mollie' })).toHaveAttribute(
        'href',
        'https://www.mollie.com/nl/pricing',
    );
    await expect(page.getByText('Laatst gecontroleerd op 20 dec 2026.')).toBeVisible();
    await expect(page.getByRole('link', { name: 'Neem contact met ons op.' })).toHaveAttribute('href', '/contact');
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'prijzen');

    await page.getByRole('link', { name: 'Voetnoot 3', exact: true }).click();
    await expect(page).toHaveURL(/#note-mollie$/);
    await expect(page.locator('#note-mollie')).toContainText('€ 0,32');
    await page.getByRole('link', { name: 'Terug naar voetnoot 3 in de tekst' }).click();
    await expect(page).toHaveURL(/#ref-mollie$/);

    const question = page.getByRole('button', { name: 'Wat als de donaties stoppen?' });
    await question.click();
    await expect(question).toHaveAttribute('aria-expanded', 'true');
    await expect(page.getByText(/OpenCash kost €\s29,71 per maand/)).toBeVisible();
    await expectNoAxeViolations(page);

    // Reflow at 320 px: the page itself never scrolls sideways.
    await page.setViewportSize({ width: 320, height: 800 });
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(320);
    await page.setViewportSize({ width: 390, height: 844 });
    await expectNoAxeViolations(page);
});

test('the prices read in English after the switch', async ({ page }, testInfo) => {
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto('/prijzen');
    await chooseLanguage(page, 'English');
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('Pricing');
    await expect(page.getByText('Last checked on Dec 20, 2026.')).toBeVisible();
    await expect(page.getByRole('link', { name: 'Get in touch with us.' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'prijzen-en');
});
