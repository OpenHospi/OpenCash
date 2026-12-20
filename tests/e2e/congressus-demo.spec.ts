// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

// The opt-in journey of #995 against the Congressus demo administration: the penningmeester connects
// the demo website as the issuer and its API key, the member sync brings in the demo members, and a
// synthetic demo member signs in through "Inloggen via je vereniging" without an invitation and
// hands in a declaratie. It reads only the CONGRESSUS_TEST_* keys the live checks of #1045 read,
// from the environment file the live checks use, and skips without them. Run it with
// `scripts/dev/live-checks.sh congressus-journey`. No trace, screenshot or video is kept, because
// the pages hold the demo's secrets. No specification governs this: our own design.

import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { parseEnv } from 'node:util';

import { expect, type Page, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { authenticator, invite } from './session';

const NAMES = [
    'CONGRESSUS_TEST_ISSUER',
    'CONGRESSUS_TEST_OIDC_CLIENT_ID',
    'CONGRESSUS_TEST_OIDC_CLIENT_SECRET',
    'CONGRESSUS_TEST_API_KEY',
    'CONGRESSUS_TEST_MEMBER_USERNAME',
    'CONGRESSUS_TEST_MEMBER_PASSWORD',
    'CONGRESSUS_TEST_TREASURER_USERNAME',
    'CONGRESSUS_TEST_TREASURER_PASSWORD',
] as const;

/** The demo's keys from the live checks' environment file, or the names of what is missing. */
function demoKeys(): { keys?: Record<(typeof NAMES)[number], string>; missing: string[] } {
    const dir = process.env.OPENCASH_LIVE_ENV_DIR;
    const file = dir && path.join(dir, '.env');
    if (!file || !existsSync(file)) return { missing: ['OPENCASH_LIVE_ENV_DIR/.env'] };
    const parsed = parseEnv(readFileSync(file, 'utf8'));
    const keys = Object.fromEntries(NAMES.map((name) => [name, parsed[name]?.trim() ?? '']));
    const missing = NAMES.filter((name) => !keys[name]);
    return missing.length ? { missing } : { keys: keys as Record<(typeof NAMES)[number], string>, missing };
}

const { keys, missing } = demoKeys();

test.use({ trace: 'off', screenshot: 'off', video: 'off', viewport: { width: 1440, height: 900 } });

/** A small synthetic receipt: a 1 by 1 grey PNG. */
const RECEIPT = Buffer.from(
    'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAAAAAA6fptVAAAACklEQVR4nGNgAAAAAgABSK+kcQAAAABJRU5ErkJggg==',
    'base64',
);

/** Runs the queued jobs of every queue the journey dispatches for `seconds`, so a job one of them
 * queues runs too. */
function work(seconds: number) {
    const binary = process.env.OPENCASH_BIN;
    if (!binary) throw new Error('global-setup.ts sets OPENCASH_BIN');
    const args = ['queue:work', '--queue=congressus,default', `--max-time=${seconds}`, '--sleep=1'];
    const run = spawnSync(binary, args, {
        encoding: 'utf8',
        env: { ...process.env, MAIL_MAILER: 'log', LOG_CHANNEL: 'stderr', NO_COLOR: '1' },
    });
    expect(run.status, 'the queue worker').toBe(0);
}

/** Signs the demo member in at the Congressus website, giving consent when it asks, until the browser
 * is back at OpenCash on `opencash`. */
async function congressusSignIn(page: Page, opencash: string, username: string, password: string) {
    const deadline = Date.now() + 120_000;
    await page.waitForURL((url) => url.origin !== opencash);
    while (new URL(page.url()).origin !== opencash) {
        expect(Date.now() < deadline, 'the Congressus sign-in finished').toBe(true);
        const secret = page.locator('input[type="password"]:visible');
        if (await secret.count()) {
            await page
                .locator('input[type="email"]:visible, input[type="text"]:visible, input[name*="user"]:visible')
                .first()
                .fill(username);
            await secret.first().fill(password);
            await Promise.all([page.waitForLoadState('load'), secret.first().press('Enter')]);
            continue;
        }
        const allow = page
            .locator('form button[type="submit"]:visible, form input[type="submit"]:visible')
            .filter({ hasText: /toestaan|autoriseer|authori[sz]e|allow|accept|akkoord|ja\b/i });
        if (await allow.count()) {
            await Promise.all([page.waitForLoadState('load'), allow.first().click()]);
            continue;
        }
        await page.waitForTimeout(500);
    }
}

test('a synced Congressus member signs in through the demo issuer and hands in a declaratie', async ({
    browser,
    page,
}, testInfo) => {
    test.skip(!keys, `not set: ${missing.join(', ')}`);
    if (!keys) return;
    test.setTimeout(600_000);
    const name = `Studievereniging Demo ${Date.now()}`;
    const { link } = invite(testInfo, { name });
    await authenticator(page, { transport: 'internal' });
    await page.goto(link);
    await page.getByRole('button', { name: 'Passkey aanmaken' }).click();
    await page.getByRole('button', { name: 'Downloaden' }).click();
    await page.getByRole('button', { name: 'Verder naar OpenCash' }).click();

    // The demo website as the issuer; its app has this server's callback as the redirect URI.
    await page.goto('/settings/sign-in');
    await page.getByRole('radio', { name: /Congressus/ }).click();
    await page.getByRole('textbox', { name: 'Adres van je Congressus-website' }).fill(keys.CONGRESSUS_TEST_ISSUER);
    await page.getByLabel('Client ID').fill(keys.CONGRESSUS_TEST_OIDC_CLIENT_ID);
    await page.getByLabel('Client secret').fill(keys.CONGRESSUS_TEST_OIDC_CLIENT_SECRET);
    await page.getByRole('button', { name: 'Opslaan', exact: true }).click();
    await expect(page.getByText('Nog niet getest', { exact: true })).toBeVisible({ timeout: 30_000 });

    // Members see the issuer only after a sign-in through it worked: the penningmeester tests it with
    // an own demo account, which links that account too.
    await page.getByRole('button', { name: 'Testen' }).click();
    await congressusSignIn(
        page,
        new URL(page.url()).origin,
        keys.CONGRESSUS_TEST_TREASURER_USERNAME,
        keys.CONGRESSUS_TEST_TREASURER_PASSWORD,
    );
    await expect(page.getByText('Werkt', { exact: true })).toBeVisible({ timeout: 30_000 });

    // The API key: saving it starts the member sync at once, which brings the demo members in without
    // a mail.
    await page.goto('/settings/koppelingen/congressus');
    await page.getByRole('button', { name: 'Koppelen' }).click();
    await page.getByLabel('API-sleutel').fill(keys.CONGRESSUS_TEST_API_KEY);
    await page.getByRole('dialog').getByRole('button', { name: 'Opslaan' }).click();
    await expect(page.getByRole('dialog')).toHaveCount(0, { timeout: 60_000 });
    work(120);
    await page.reload();
    await expect(page.getByRole('switch', { name: /Leden mogen inloggen/ })).toBeChecked();

    // The member, in a browser of their own, picks the vereniging and signs in at Congressus.
    const member = await (await browser.newContext()).newPage();
    await member.goto('/sign-in/methods');
    await member.getByRole('button', { name: 'Inloggen via je vereniging' }).click();
    const picker = member.getByRole('dialog');
    await picker.getByRole('combobox').fill(name);
    const opencash = new URL(member.url()).origin;
    await picker.getByRole('option', { name: new RegExp(name) }).click();
    await congressusSignIn(
        member,
        opencash,
        keys.CONGRESSUS_TEST_MEMBER_USERNAME,
        keys.CONGRESSUS_TEST_MEMBER_PASSWORD,
    );
    await expect(member.getByText('Mijn declaraties')).toBeVisible({ timeout: 30_000 });
    await expectNoAxeViolations(member);

    await member.getByRole('link', { name: 'Declaraties', exact: true }).click();
    await member.getByRole('button', { name: 'Nieuwe declaratie' }).click();
    const dialog = member.getByRole('dialog');
    await dialog.getByLabel('Bon').setInputFiles({ name: 'bon.png', mimeType: 'image/png', buffer: RECEIPT });
    await dialog.getByLabel('Datum van de uitgave').fill(new Date().toISOString().slice(0, 10));
    await dialog.getByRole('textbox', { name: /Bedrag/ }).fill('12,50');
    await dialog.getByLabel('Omschrijving').fill('Synthetische boodschappen');
    await dialog.getByLabel('IBAN').fill('NL04TEST0000000007');
    await dialog.getByLabel('Naam rekeninghouder').fill('Synthetisch Demolid');
    await dialog.getByRole('button', { name: 'Indienen' }).click();
    await expect(member.getByRole('heading', { level: 1, name: /^Declaratie \d+$/ })).toBeVisible();
    await expect(member.getByText('Ingediend').first()).toBeVisible();
    await expectNoAxeViolations(member);
    await member.context().close();
});
