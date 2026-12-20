// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { chooseLanguage } from './language-menu';
import { screenshot, signInAsPenningmeester } from './session';

test('a guest reads the landing page and goes to the sign-in', async ({ page }, testInfo) => {
    const hosts = new Set<string>();
    page.on('request', (request) => hosts.add(new URL(request.url()).host));
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto('/');

    await expect(page).toHaveTitle('OpenCash: gratis boekhouding voor verenigingen');
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('Voor studenten, door studenten.');
    for (const name of [
        'Wat OpenCash doet',
        'Voor verenigingen',
        'Privacy en veiligheid',
        'Gratis, voor altijd',
        'Open source',
    ]) {
        await expect(page.getByRole('heading', { level: 2, name })).toBeVisible();
    }
    // The hero shows the app in the page's own theme: one of its two screenshots is in view.
    await expect(page.getByRole('img', { name: 'Het overzicht van een voorbeeldvereniging' })).toBeVisible();
    // scripts/e2e/serve.sh opens the signup, so the button links to it; tests/it/signup.rs holds the
    // closed state, where it reads "Binnenkort" and links nowhere.
    await expect(page.getByRole('link', { name: 'Vereniging aanmelden' })).toHaveAttribute('href', '/aanmelden');
    // Only donating is still to come; the issuer sign-in and the btw overview are built.
    await expect(page.getByRole('main').getByText('Binnenkort', { exact: true })).toHaveCount(1);
    await expect(page.getByRole('link', { name: 'Bekijk de code op GitHub' })).toHaveAttribute(
        'href',
        'https://github.com/OpenHospi/OpenCash',
    );
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'landing');

    await page.keyboard.press('Tab');
    await expect(page.getByRole('link', { name: 'Naar de inhoud' })).toBeFocused();

    // Reflow at 320 px: the page itself never scrolls sideways.
    await page.setViewportSize({ width: 320, height: 800 });
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(320);
    await page.setViewportSize({ width: 390, height: 844 });
    await expectNoAxeViolations(page);

    expect([...hosts]).toEqual([new URL(page.url()).host]);

    await page.getByRole('main').getByRole('link', { name: 'Inloggen' }).click();
    await expect(page).toHaveURL('/sign-in');
});

test('the landing page holds still for whoever asks for less motion', async ({ page }) => {
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await page.goto('/');
    await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
    expect(await page.evaluate(() => document.getAnimations().length)).toBe(0);
});

test('the landing page reads in English after the switch', async ({ page }, testInfo) => {
    await page.goto('/');
    await chooseLanguage(page, 'English');
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('By students, for students.');
    await expect(page.getByRole('heading', { level: 2, name: 'Privacy and security' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'landing-en');
    await expect(page).toHaveTitle('OpenCash: free bookkeeping for associations');
    await expect(page.locator('meta[name=description]')).toHaveAttribute('content', /^Free, open source bookkeeping/);
});

test('a signed-in user goes from the landing page to Overzicht', async ({ page }, testInfo) => {
    await signInAsPenningmeester(page, testInfo);
    await page.goto('/');
    await expect(page).toHaveURL('/home');
    await expect(page.getByRole('heading', { level: 1, name: 'Overzicht' })).toBeVisible();
});
