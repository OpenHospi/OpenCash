// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { spawnSync } from 'node:child_process';
import { mkdirSync, readFileSync } from 'node:fs';
import path from 'node:path';

import { expect, test, type Page, type TestInfo } from '@playwright/test';

import { expectNoAxeViolations } from './axe';

/**
 * Creates a vereniging with the console command and returns its slug and the invitation link the
 * e-mail carries (the log mailer writes it to the command's output).
 */
function invite(testInfo: TestInfo) {
    const slug = `proef-${testInfo.project.name}-${Date.now()}`;
    const run = spawnSync(
        'cargo',
        [
            'run',
            '--locked',
            '--quiet',
            '--',
            'vereniging:create',
            'Studievereniging Proef',
            'Sam Proef',
            'sam@example.test',
            '2026-09-01',
            '--slug',
            slug,
        ],
        {
            encoding: 'utf8',
            env: { ...process.env, MAIL_MAILER: 'log', LOG_CHANNEL: 'stderr', QUEUE_CONNECTION: 'sync' },
        },
    );
    expect(run.status, run.stderr).toBe(0);
    const link = /https?:\/\/[^\s"\\]+\/invitations\/[^\s"\\]+/.exec(run.stderr)?.[0];
    expect(link).toBeTruthy();
    return { slug, link: new URL(link ?? '').pathname + new URL(link ?? '').search };
}

/** Adds Chrome's virtual authenticator (DevTools WebAuthn domain) to the page. */
async function authenticator(page: Page, options: { transport: 'internal' | 'usb'; isUserVerified?: boolean }) {
    const client = await page.context().newCDPSession(page);
    await client.send('WebAuthn.enable');
    await client.send('WebAuthn.addVirtualAuthenticator', {
        options: {
            protocol: 'ctap2',
            transport: options.transport,
            hasResidentKey: true,
            hasUserVerification: true,
            isUserVerified: options.isUserVerified ?? true,
            automaticPresenceSimulation: true,
        },
    });
    return client;
}

/** Writes a screenshot of the page, on a desktop and on a phone, when OPENCASH_SCREENSHOTS names a folder. */
async function screenshot(page: Page, testInfo: TestInfo, name: string) {
    const folder = process.env.OPENCASH_SCREENSHOTS;
    if (!folder) {
        return;
    }
    mkdirSync(folder, { recursive: true });
    const desktop = page.viewportSize();
    await page.screenshot({ path: path.join(folder, `${name}-desktop-${testInfo.project.name}.png`), fullPage: true });
    await page.setViewportSize({ width: 390, height: 844 });
    await page.screenshot({ path: path.join(folder, `${name}-phone-${testInfo.project.name}.png`), fullPage: true });
    if (desktop) {
        await page.setViewportSize(desktop);
    }
}

test('an invited penningmeester enrols a passkey, keeps the codes and signs in again', async ({ page }, testInfo) => {
    test.setTimeout(120_000);
    const { slug, link } = invite(testInfo);
    await authenticator(page, { transport: 'internal' });

    await page.goto(link);
    await expect(page.getByRole('heading', { level: 1, name: 'Maak je passkey aan' })).toBeVisible();
    await expect(page.locator('input[type=password]')).toHaveCount(0);
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, '1-passkey-aanmaken');

    await page.getByRole('button', { name: 'Passkey aanmaken' }).click();
    await expect(page.getByRole('heading', { level: 1, name: 'Bewaar je herstelcodes' })).toBeVisible();
    const codes = page.getByRole('list', { name: 'Herstelcodes' }).getByRole('listitem');
    await expect(codes).toHaveCount(10);
    const next = page.getByRole('button', { name: 'Verder naar OpenCash' });
    await expect(next).toBeDisabled();
    await expect(next).toHaveAccessibleDescription(/alleen weer binnen met een nieuwe uitnodiging van het bestuur/);
    await next.click({ force: true });
    await next.focus();
    await expect(next).toBeFocused();
    await page.keyboard.press('Enter');
    await expect(page.getByRole('heading', { level: 1, name: 'Bewaar je herstelcodes' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, '2-herstelcodes');

    const downloading = page.waitForEvent('download');
    await page.getByRole('button', { name: 'Downloaden' }).click();
    const download = await downloading;
    expect(download.suggestedFilename()).toMatch(/^opencash-herstelcodes-\d{4}-\d{2}-\d{2}\.txt$/);
    const file = readFileSync(await download.path(), 'utf8');
    expect(file).toContain('Vereniging: Studievereniging Proef');
    for (const code of await codes.allTextContents()) {
        expect(file).toContain(code.replaceAll(' ', ''));
    }
    await expect(page.getByRole('status')).toHaveText('De codes zijn gedownload. Je kunt verder.');
    await expect(next).toBeEnabled();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, '2-herstelcodes-gedownload');

    await next.click();
    await expect(page.getByRole('heading', { level: 1, name: 'Overzicht' })).toBeVisible();
    await expect(page.getByText('Welkom, Sam Proef.')).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, '3-ingelogd');

    await page.getByRole('button', { name: /Sam Proef/ }).click();
    await page.getByRole('menuitem', { name: 'Uitloggen', exact: true }).click();
    await expect(page.getByRole('heading', { level: 1, name: 'Inloggen' })).toBeVisible();

    await page.goto(`/v/${slug}`);
    await expect(page.getByText('Log in bij Studievereniging Proef.')).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, '4-inloglink-vereniging');
    await page.getByRole('button', { name: 'Inloggen met passkey' }).click();
    await expect(page.getByRole('heading', { level: 1, name: 'Overzicht' })).toBeVisible();

    await page.getByRole('button', { name: /Sam Proef/ }).click();
    await page.getByRole('menuitem', { name: 'Overal uitloggen' }).click();
    await expect(page.getByRole('heading', { level: 1, name: 'Inloggen' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, '5-inloggen-e-mail');

    await page.getByLabel('E-mailadres').fill('sam@example.test');
    await page.getByRole('button', { name: 'Verder' }).click();
    await expect(page.getByText('Log in bij je vereniging.')).toBeVisible();
    await screenshot(page, testInfo, '6-passkey-vragen');
    await page.getByRole('button', { name: 'Inloggen met passkey' }).click();
    await expect(page.getByRole('heading', { level: 1, name: 'Overzicht' })).toBeVisible();
});

test('a hardware security key enrols and signs in', async ({ page }, testInfo) => {
    test.setTimeout(120_000);
    const { slug, link } = invite(testInfo);
    await authenticator(page, { transport: 'usb' });

    await page.goto(link);
    await page.getByRole('button', { name: 'Passkey aanmaken' }).click();
    await expect(page.getByRole('heading', { level: 1, name: 'Bewaar je herstelcodes' })).toBeVisible();
    const next = page.getByRole('button', { name: 'Verder naar OpenCash' });
    await expect(next).toBeDisabled();
    await page.context().grantPermissions(['clipboard-read', 'clipboard-write']);
    await page.getByRole('button', { name: 'Kopiëren' }).click();
    await expect(page.getByRole('status')).toHaveText('De codes zijn gekopieerd. Je kunt verder.');
    const shown = await page.getByRole('list', { name: 'Herstelcodes' }).getByRole('listitem').allTextContents();
    const copied = await page.evaluate(() => navigator.clipboard.readText());
    expect(copied).toBe(shown.map((code) => code.replaceAll(' ', '')).join('\n'));
    await expect(next).toBeEnabled();
    await next.click();
    await page.getByRole('button', { name: /Sam Proef/ }).click();
    await page.getByRole('menuitem', { name: 'Uitloggen', exact: true }).click();
    await expect(page.getByRole('heading', { level: 1, name: 'Inloggen' })).toBeVisible();

    await page.goto(`/v/${slug}`);
    await page.getByRole('button', { name: 'Inloggen met passkey' }).click();
    await expect(page.getByRole('heading', { level: 1, name: 'Overzicht' })).toBeVisible();
});

test('a passkey prompt without a working authenticator shows why', async ({ page }, testInfo) => {
    const { slug } = invite(testInfo);
    await authenticator(page, { transport: 'internal', isUserVerified: false });

    await page.goto(`/v/${slug}`);
    await page.getByRole('button', { name: 'English' }).click();
    await expect(page.getByRole('heading', { level: 1, name: 'Sign in with your passkey' })).toBeVisible();
    await page.getByRole('button', { name: 'Sign in with passkey' }).click();
    await expect(page.getByRole('alert')).toContainText('Signing in was cancelled.');
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, '7-afgebroken-en');
});
