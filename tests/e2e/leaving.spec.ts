// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { authenticator, screenshot, seedCast } from './session';

test('one bestuurslid proposes the end date, a second confirms it, and the bestuur withdraws it', async ({
    browser,
}, testInfo) => {
    test.setTimeout(180_000);
    const cast = seedCast();
    const signIn = async (role: string) => {
        const link = cast.invitations.find((invitation) => invitation.role === role)?.link ?? '';
        const page = await (await browser.newContext()).newPage();
        await authenticator(page, { transport: 'internal' });
        await page.goto(link);
        await page.getByRole('button', { name: 'Passkey aanmaken' }).click();
        await page.getByRole('button', { name: 'Downloaden' }).click();
        await page.getByRole('button', { name: 'Verder naar OpenCash' }).click();
        await page.getByRole('link', { name: 'Instellingen' }).click();
        await page.getByRole('link', { name: 'Export en opzeggen' }).click();
        await expect(page.getByRole('heading', { level: 2, name: 'Export en opzeggen' })).toBeVisible();
        return page;
    };

    const pen = await signIn('penningmeester');
    await pen.getByRole('button', { name: 'Opzeggen' }).click();
    await expect(pen.getByText('Bevestig dat de vereniging haar administratie zelf bewaart.')).toBeVisible();
    await expectNoAxeViolations(pen);

    await pen.getByRole('button', { name: 'Einddatum' }).click();
    await pen.locator(`[data-day="${lastOfThisMonth()}"] button`).click();
    await pen.getByRole('checkbox', { name: 'De vereniging bewaart haar administratie zelf, 7 jaar lang' }).click();
    await pen.getByRole('button', { name: 'Opzeggen' }).click();
    await expect(pen.getByText(/^Je stelde .* voor als laatste dag\./)).toBeVisible();
    await expect(pen.getByRole('button', { name: 'Bevestigen' })).toHaveCount(0);
    await expectNoAxeViolations(pen);
    await screenshot(pen, testInfo, 'opzeggen-voorstel');

    const bestuur = await signIn('bestuur');
    await expect(bestuur.getByText(/^Sam Proef stelt .* voor als laatste dag\./)).toBeVisible();
    await expectNoAxeViolations(bestuur);
    await screenshot(bestuur, testInfo, 'opzeggen-bevestigen');
    await bestuur.getByRole('checkbox', { name: 'De vereniging bewaart haar administratie zelf, 7 jaar lang' }).click();
    await bestuur.getByRole('button', { name: 'Bevestigen' }).click();
    await expect(bestuur.getByText(/^Laatste dag: /)).toBeVisible();
    await expect(bestuur.getByRole('button', { name: 'Einddatum verzetten' })).toBeVisible();
    await expectNoAxeViolations(bestuur);
    await screenshot(bestuur, testInfo, 'opzeggen');

    await bestuur.getByRole('button', { name: 'Intrekken' }).click();
    await expect(bestuur.getByText('Na opzeggen 30 dagen alleen lezen, daarna wordt alles verwijderd.')).toBeVisible();
    await expectNoAxeViolations(bestuur);
});

// The last day of the month the calendar opens on, today or later, as the form sends it.
function lastOfThisMonth() {
    const today = new Date();
    const last = new Date(today.getFullYear(), today.getMonth() + 1, 0);
    return `${last.getFullYear()}-${String(last.getMonth() + 1).padStart(2, '0')}-${String(last.getDate()).padStart(2, '0')}`;
}
