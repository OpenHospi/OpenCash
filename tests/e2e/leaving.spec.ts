// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from './test';

import { expectNoAxeViolations } from './axe';
import { authenticator, clickThrough, screenshot, seedCast } from './session';

test('one bestuurslid sets the end date and another withdraws it', async ({ browser }, testInfo) => {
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
        await clickThrough(page.getByRole('link', { name: 'Export en opzeggen' }));
        await expect(page.getByRole('heading', { level: 2, name: 'Export en opzeggen' })).toBeVisible();
        return page;
    };

    const pen = await signIn('penningmeester');
    await clickThrough(pen.getByRole('button', { name: 'Opzeggen' }));
    await expect(pen.getByText('Bevestig dat de vereniging haar administratie zelf bewaart.')).toBeVisible();
    await expectNoAxeViolations(pen);

    await pen.getByRole('button', { name: 'Einddatum' }).click();
    await pen.locator(`[data-day="${lastOfThisMonth()}"] button`).click();
    await pen.getByRole('checkbox', { name: 'De vereniging bewaart haar administratie zelf, 7 jaar lang' }).click();
    await clickThrough(pen.getByRole('button', { name: 'Opzeggen' }));
    await expect(pen.getByText(/^Laatste dag: /)).toBeVisible();
    await expect(pen.getByRole('button', { name: 'Einddatum verzetten' })).toBeVisible();
    await expectNoAxeViolations(pen);
    await screenshot(pen, testInfo, 'opzeggen');

    const bestuur = await signIn('bestuur');
    await expect(bestuur.getByText(/^Laatste dag: /)).toBeVisible();
    await clickThrough(bestuur.getByRole('button', { name: 'Opzegging intrekken' }));
    await expect(bestuur.getByText('Na opzeggen 30 dagen alleen lezen, daarna wordt alles verwijderd.')).toBeVisible();
    await expectNoAxeViolations(bestuur);
});

test('during the read-only days a bestuurslid sees the withdrawal', async ({ page }) => {
    await page.goto('/_fixtures/instellingen/export?state=alleen-lezen');
    await expect(page.getByText(/^Alleen lezen tot en met /)).toBeVisible();
    await expect(page.getByRole('button', { name: 'Opzegging intrekken' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Einddatum verzetten' })).toHaveCount(0);
    await expectNoAxeViolations(page);
    await page.goto('/_fixtures/instellingen/export?state=alleen-lezen&role=kascommissie');
    await expect(page.getByRole('button', { name: 'Opzegging intrekken' })).toHaveCount(0);
});

// The last day of the month the calendar opens on, today or later, as the form sends it.
function lastOfThisMonth() {
    const today = new Date();
    const last = new Date(today.getFullYear(), today.getMonth() + 1, 0);
    return `${last.getFullYear()}-${String(last.getMonth() + 1).padStart(2, '0')}-${String(last.getDate()).padStart(2, '0')}`;
}
