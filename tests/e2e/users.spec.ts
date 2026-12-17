// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { authenticator, invite, screenshot } from './session';

test('the penningmeester sees users and roles and cannot leave the vereniging without one', async ({
    page,
}, testInfo) => {
    test.setTimeout(120_000);
    const { link } = invite(testInfo);
    await authenticator(page, { transport: 'internal' });

    await page.goto(link);
    await page.getByRole('button', { name: 'Passkey aanmaken' }).click();
    await page.getByRole('button', { name: 'Downloaden' }).click();
    await page.getByRole('button', { name: 'Verder naar OpenCash' }).click();
    await page.getByRole('link', { name: 'Instellingen' }).click();

    await expect(page.getByRole('heading', { level: 2, name: 'Gebruikers en rollen' })).toBeVisible();
    const row = page.getByRole('row', { name: /Sam Proef/ });
    // The role is in the row twice: under the name for a phone, in its own column otherwise.
    await expect(row.getByText('Penningmeester').filter({ visible: true })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'gebruikers-en-rollen');

    await row.getByRole('button', { name: 'Acties voor Sam Proef' }).click();
    await page.getByRole('menuitem', { name: 'Rol intrekken' }).click();
    await expect(page.getByRole('alertdialog')).toBeVisible();
    await expectNoAxeViolations(page);
    await page.getByRole('button', { name: 'Rol intrekken' }).click();
    await expect(page.getByText('De vereniging houdt altijd minstens één penningmeester.')).toBeVisible();
    await expect(row.getByText('Penningmeester').filter({ visible: true })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'gebruikers-en-rollen-laatste-penningmeester');
});
