// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { clickThrough, screenshot, signInAsPenningmeester } from './session';

test('a penningmeester changes the name and asks a new e-mail address', async ({ page }, testInfo) => {
    await signInAsPenningmeester(page, testInfo);
    await page.goto('/account/profiel');
    await expect(page.getByRole('heading', { level: 2, name: 'Profiel' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'account-profiel');

    const name = page.getByLabel('Naam');
    await name.fill('Sam Synthetisch');
    await clickThrough(page.getByRole('button', { name: 'Opslaan' }));
    await expect(page.getByRole('status').filter({ hasText: 'Opgeslagen.' })).toBeVisible();
    await expect(name).toHaveValue('Sam Synthetisch');

    await page.getByLabel('Nieuw e-mailadres').fill('nieuw@example.test');
    await clickThrough(page.getByRole('button', { name: 'Bevestigingslink sturen' }));
    await expect(page.getByText('We stuurden een link naar nieuw@example.test.', { exact: false })).toBeVisible();
    await expectNoAxeViolations(page);
});

test('a long e-mail address stays readable on a phone', async ({ page }, testInfo) => {
    // A synthetic address of 60 characters, unique per run.
    const local = `sam.${testInfo.project.name}.${testInfo.workerIndex}.${Date.now()}.`;
    const email = `${local.padEnd(47, 'x')}@example.test`;
    expect(email).toHaveLength(60);
    await signInAsPenningmeester(page, testInfo, email);
    await page.goto('/account/profiel');
    const address = page.getByRole('definition').filter({ hasText: email });
    await expect(address).toHaveText(email);

    for (const width of [320, 390]) {
        await page.setViewportSize({ width, height: 800 });
        // WCAG 2.2 SC 1.4.10 Reflow: the page never scrolls sideways, and the address wraps inside the page.
        expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(width);
        const box = await address.boundingBox();
        expect(box && box.x + box.width).toBeLessThanOrEqual(width);
        expect(await address.evaluate((element) => element.scrollWidth - element.clientWidth)).toBe(0);
        await expectNoAxeViolations(page);
    }
    await page.setViewportSize({ width: 1280, height: 720 });
    await screenshot(page, testInfo, 'account-profiel-long-email');
});

test('a penningmeester makes new recovery codes after a fresh sign-in', async ({ page }, testInfo) => {
    await signInAsPenningmeester(page, testInfo);
    await page.goto('/account/herstelcodes');
    await expect(page.getByRole('heading', { level: 2, name: 'Herstelcodes' })).toBeVisible();
    await expect(page.getByText('10 van 10 codes over')).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'account-herstelcodes');

    await page.getByRole('button', { name: 'Nieuwe codes maken' }).click();
    const dialog = page.getByRole('alertdialog', { name: 'Nieuwe herstelcodes maken?' });
    await expect(dialog).toBeVisible();
    await expectNoAxeViolations(page);
    await clickThrough(dialog.getByRole('button', { name: 'Nieuwe codes maken' }));
    await expect(page.getByRole('list', { name: 'Herstelcodes' }).getByRole('listitem')).toHaveCount(10);
});

test('a penningmeester sees this session and picks the language and theme', async ({ page }, testInfo) => {
    await signInAsPenningmeester(page, testInfo);
    await page.goto('/account/sessies');
    const sessions = page.getByRole('list', { name: 'Sessies' });
    await expect(sessions.getByText('Dit apparaat')).toBeVisible();
    await expect(page.getByText('Je bent alleen hier ingelogd.')).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'account-sessies');

    await page.goto('/account/weergave');
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'account-weergave');
    await clickThrough(page.getByRole('radio', { name: 'English' }));
    await expect(page.getByRole('heading', { level: 2, name: 'Appearance' })).toBeVisible();
    await page.getByRole('radio', { name: 'Dark' }).click();
    await expect(page.locator('html')).toHaveClass(/dark/);
});
