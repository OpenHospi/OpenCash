// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { screens } from './screens';

for (const { slug, path } of screens) {
    test(`the ${slug} screen has one h1 and passes the axe scan`, async ({ page }) => {
        await page.goto(path);
        await expect(page.getByRole('heading', { level: 1 })).toHaveCount(1);
        await expect(page.getByRole('main')).toHaveCount(1);
        await expectNoAxeViolations(page);
    });

    test(`the ${slug} screen reflows at 320 px`, async ({ page }) => {
        await page.setViewportSize({ width: 320, height: 640 });
        await page.goto(path);
        await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
        expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(320);
    });
}

for (const path of ['/_fixtures/mail', '/_fixtures/mail?soort=code']) {
    test(`the e-mail ${path} has the OpenCash logo and passes the axe scan`, async ({ page }) => {
        await page.goto(path);
        await expect(page.getByRole('img', { name: 'OpenCash' })).toHaveCount(1);
        await expectNoAxeViolations(page);
    });
}

test('the signup code takes six digits and waits before a new code', async ({ page }) => {
    await page.goto('/_fixtures/aanmelden?stap=2');
    const code = page.getByRole('textbox', { name: 'Code uit de e-mail' });
    await code.pressSequentially('12a3456');
    await expect(code).toHaveValue('123456');
    await expect(page.getByRole('button', { name: 'Nieuwe code sturen' })).toBeDisabled();
});

test('a wrong signup code says how many attempts are left', async ({ page }) => {
    await page.goto('/_fixtures/aanmelden?stap=2&code=fout');
    const code = page.getByRole('textbox', { name: 'Code uit de e-mail' });
    await expect(code).toHaveAttribute('aria-invalid', 'true');
    await expect(code).toHaveAccessibleDescription(/Nog 2 pogingen/);
});

test('the passkey step follows the code step of the signup', async ({ page }) => {
    await page.goto('/_fixtures/aanmelden?stap=3');
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('Passkey');
    await expect(page.getByRole('button', { name: 'Passkey aanmaken' })).toBeVisible();
});

test('only the penningmeester gets the review actions of a waiting declaratie', async ({ page }) => {
    await page.goto('/_fixtures/declaraties/19');
    await expect(page.getByRole('button', { name: 'Goedkeuren' })).toBeVisible();
    await expect(page.getByText('NL02 •••• •••• ••67 89')).toBeVisible();
    await page.goto('/_fixtures/declaraties/19?role=declaratieIndiener');
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('Declaratie 19');
    await expect(page.getByRole('button', { name: 'Goedkeuren' })).toHaveCount(0);
    await page.goto('/_fixtures/declaraties/14');
    await expect(page.getByRole('button', { name: 'Goedkeuren' })).toHaveCount(0);
});

test('a declaratie row opens its page from anywhere on the row', async ({ page }) => {
    await page.goto('/_fixtures/declaraties');
    const row = page.getByRole('row', { name: /Treinkaartje sponsorgesprek/ });
    // The stretched link lies over the cell, so the click goes where a person clicks, not to the cell node.
    const box = await row.getByRole('cell').last().boundingBox();
    expect(box).not.toBeNull();
    if (box) await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
    await expect(page).toHaveURL(/\/_fixtures\/declaraties\/17$/);
});

test('the receivable card opens the saldibalans of the debiteuren', async ({ page }) => {
    await page.goto('/_fixtures/home');
    await page.getByRole('link', { name: 'Te ontvangen' }).click();
    await expect(page).toHaveURL(/saldibalans\?rekeningen=debiteuren$/);
    await expect(page.getByRole('link', { name: /Rekening 1200 Debiteuren openen/ })).toBeVisible();
    await expect(page.getByRole('link', { name: /Rekening 1100/ })).toHaveCount(0);
});

test('the signup waits for the recovery codes to be kept', async ({ page, context }) => {
    await context.grantPermissions(['clipboard-read', 'clipboard-write']);
    await page.goto('/_fixtures/aanmelden?stap=4');
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('Herstelcodes');
    const next = page.getByRole('button', { name: 'Volgende' });
    await expect(next).toHaveAttribute('aria-disabled', 'true');
    await page.getByRole('button', { name: 'Kopiëren' }).click();
    await expect(page.getByRole('status')).toHaveText('Gekopieerd.');
    await expect(next).not.toHaveAttribute('aria-disabled', 'true');
    await expect(next).toHaveAttribute('href', '/_fixtures/aanmelden?stap=5');
});
