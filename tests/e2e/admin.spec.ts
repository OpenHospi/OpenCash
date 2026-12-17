// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';

test('admin sign-in is off on a server without the Google Workspace settings', async ({ page }) => {
    await page.goto('/admin/sign-in');
    await expect(page.getByRole('heading', { level: 1, name: 'Inloggen bij OpenCash-beheer' })).toBeVisible();
    await expect(page.getByText('Inloggen bij het beheer staat uit op deze server.')).toBeVisible();
    await expect(page.getByRole('link', { name: 'Inloggen met Google' })).toHaveCount(0);
    await expectNoAxeViolations(page);
});

test('the bestuur starts a deletion only after it ticks that no preservation order runs', async ({ page }) => {
    await page.goto('/_fixtures/beheer/vereniging');
    await page.getByRole('button', { name: 'Verwijderen starten' }).click();
    const dialog = page.getByRole('alertdialog');
    await expect(dialog).toBeVisible();
    await expectNoAxeViolations(page);
    const start = dialog.getByRole('button', { name: 'Verwijderen starten' });
    await expect(start).toBeDisabled();
    await dialog.getByRole('checkbox').check();
    await expect(start).toBeEnabled();
    await dialog.getByRole('button', { name: 'Annuleren' }).click();

    await page.getByRole('button', { name: 'Schorsen' }).click();
    await expect(page.getByRole('alertdialog')).toBeVisible();
    await expectNoAxeViolations(page);
});

test('support reads the metadata and gets no decisions of the bestuur', async ({ page }) => {
    await page.goto('/_fixtures/beheer/vereniging?role=support');
    await expect(page.getByRole('heading', { level: 1, name: 'Studentenvereniging Voorbeeld' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Schorsen' })).toHaveCount(0);
    await expect(page.getByRole('button', { name: 'Verwijderen starten' })).toHaveCount(0);
});
