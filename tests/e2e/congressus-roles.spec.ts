// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { screenshot } from './session';

test('the penningmeester confirms all proposals at once besides one by one', async ({ page }) => {
    await page.goto('/_fixtures/instellingen/congressus-rollen');
    await expect(page.getByRole('button', { name: 'Alles bevestigen' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Bevestigen', exact: true })).toHaveCount(4);
    await expect(page.getByText('Sam Oudbestuur is sinds')).toBeVisible();
    await expectNoAxeViolations(page);

    await page.goto('/_fixtures/instellingen/congressus-rollen?role=bestuur');
    await expect(page.getByRole('button', { name: 'Alles bevestigen' })).toHaveCount(0);

    await page.goto('/_fixtures/instellingen/congressus-rollen?state=leeg');
    await expect(page.getByRole('button', { name: 'Alles bevestigen' })).toHaveCount(0);
    await expect(page.getByText('Sam Oudbestuur is sinds')).toHaveCount(0);
});

test('the penningmeester picks the treasurer functions and maps the new year of the kascommissie', async ({
    page,
}, testInfo) => {
    await page.goto('/_fixtures/instellingen/congressus-rollen');
    const suggestion = page.getByRole('alert').filter({ hasText: 'Kascommissie 2026-2027 koppelen in plaats van' });
    await expect(suggestion).toBeVisible();
    await expect(suggestion.getByRole('button', { name: 'Koppelen' })).toBeVisible();
    const functions = page.getByLabel('Functies van de penningmeester');
    await expect(functions).toBeVisible();
    await expect(page.getByText('Penningmeester Societeit', { exact: true })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'congressus-rollen-functies');

    await functions.click();
    await expect(page.getByRole('option', { name: 'Secretaris' })).toBeVisible();
    await page.keyboard.press('Escape');

    await page.goto('/_fixtures/instellingen/congressus-rollen?role=bestuur');
    await expect(page.getByText('koppelen in plaats van')).toHaveCount(0);
    await expect(page.getByLabel('Functies van de penningmeester')).toHaveCount(0);
    await expect(page.getByText('Penningmeester Vereniging, Penningmeester Societeit')).toBeVisible();
});

for (const viewport of [
    { width: 1280, height: 800 },
    { width: 390, height: 844 },
]) {
    test(`every button of the proposals shows whole at ${viewport.width} px`, async ({ page }) => {
        await page.setViewportSize(viewport);
        await page.goto('/_fixtures/instellingen/congressus-rollen');
        const proposals = page.getByRole('table', { name: 'Voorstellen' });
        await expect(proposals.getByRole('button', { name: 'Bevestigen', exact: true })).toHaveCount(4);
        // The proposals' own scroll container shows the whole table.
        const overflow = await proposals.evaluate((table) => {
            const container = table.parentElement as HTMLElement;
            return container.scrollWidth - container.clientWidth;
        });
        expect(overflow).toBeLessThanOrEqual(1);
        for (const button of [
            page.getByRole('button', { name: 'Alles bevestigen' }),
            ...(await proposals.getByRole('button').all()),
        ]) {
            const box = await button.boundingBox();
            if (box) {
                expect(box.x).toBeGreaterThanOrEqual(0);
                expect(box.x + box.width).toBeLessThanOrEqual(viewport.width);
            }
        }
    });
}

test('a settings breadcrumb reads from Instellingen down to the page', async ({ page }) => {
    for (const [path, trail] of [
        [
            '/_fixtures/instellingen/congressus-rollen',
            ['Instellingen', 'Gebruikers en rollen', 'Rollen uit Congressus'],
        ],
        ['/_fixtures/instellingen/mollie', ['Instellingen', 'Koppelingen', 'Mollie']],
    ] as const) {
        await page.goto(path);
        await expect(page.getByRole('navigation', { name: 'Kruimelpad' }).getByRole('listitem')).toHaveText([...trail]);
    }
});
