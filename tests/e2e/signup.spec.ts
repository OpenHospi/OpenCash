// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { spawnSync } from 'node:child_process';
import { appendFileSync, readFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { authenticator, mailLogEnd, screenshot } from './session';

const mailLog = path.join(tmpdir(), `opencash-e2e-mail-${process.env.E2E_PORT ?? 8123}.log`);

/** Runs the queued jobs until the signup code e-mailed to `email` after `since` shows in the mail log. */
async function queuedSignupCode(email: string, since: number) {
    const binary = process.env.OPENCASH_BIN;
    if (!binary) throw new Error('global-setup.ts sets OPENCASH_BIN');
    for (let attempt = 0; attempt < 20; attempt++) {
        const run = spawnSync(binary, ['queue:work', '--stop-when-empty'], {
            encoding: 'utf8',
            env: { ...process.env, MAIL_MAILER: 'log', LOG_CHANNEL: 'stderr', NO_COLOR: '1' },
        });
        expect(run.status, run.stderr).toBe(0);
        appendFileSync(mailLog, run.stderr);
        const logged = readFileSync(mailLog, 'utf8').slice(since);
        const start = logged.indexOf(email);
        const code =
            start < 0 ? undefined : /Je code voor OpenCash[\s\S]*?(?<!\d)(\d{6})(?!\d)/.exec(logged.slice(start))?.[1];
        if (code) return code;
        await new Promise((resolve) => setTimeout(resolve, 500));
    }
    throw new Error('no signup code was e-mailed');
}

test('a new vereniging signs up and waits for the review', async ({ page }, testInfo) => {
    test.setTimeout(180_000);
    const email = `pen-${testInfo.project.name}-${Date.now()}@example.test`;
    const name = `Dispuut Proef ${testInfo.project.name} ${Date.now()}`;
    await authenticator(page, { transport: 'internal' });

    await page.goto('/aanmelden');
    await expect(page.getByRole('heading', { level: 1, name: 'Jouw e-mailadres' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'aanmelden-e-mail');
    await page.getByLabel('Naam', { exact: true }).fill('Pen Proef');
    await page.getByLabel('E-mailadres').fill(email);
    const since = mailLogEnd();
    await page.getByRole('button', { name: 'Volgende' }).click();

    await expect(page.getByRole('heading', { level: 1, name: 'Code invullen' })).toBeVisible();
    const code = await queuedSignupCode(email, since);
    await page.getByLabel('Code uit de e-mail').fill(code === '000000' ? '111111' : '000000');
    await page.getByRole('button', { name: 'Volgende' }).click();
    await expect(page.getByText('Deze code klopt niet.')).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'aanmelden-code');
    await page.getByLabel('Code uit de e-mail').fill(code);
    await page.getByRole('button', { name: 'Volgende' }).click();

    await expect(page.getByRole('heading', { level: 1, name: 'Vereniging' })).toBeVisible();
    await page.getByLabel('Naam van de vereniging').fill(name);
    await page.getByRole('checkbox', { name: 'Geen KvK-nummer' }).click();
    await page.getByLabel('Korte omschrijving').fill('Dispuut van 24 leden.');
    await page.getByLabel('Openbare link').fill('https://dispuut.example.org');
    await page.getByLabel('Plaats').fill('Utrecht');
    await page.getByRole('combobox', { name: 'Jouw rol in het bestuur' }).click();
    await page.getByRole('option', { name: 'Penningmeester' }).click();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'aanmelden-vereniging');
    await page.getByRole('button', { name: 'Volgende' }).click();

    await expect(page.getByRole('heading', { level: 1, name: 'Boekjaar en adres' })).toBeVisible();
    const date = page.getByRole('button', { name: 'Begin van het boekjaar' });
    await date.click();
    await page
        .getByRole('grid')
        .getByRole('button', { name: /^\D*1\b/ })
        .first()
        .click();
    await expect(date).not.toHaveText('Kies een datum');
    await page.getByLabel('Rol-adres voor meldingen').fill('bestuur@example.test');
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'aanmelden-boekjaar');
    await page.getByRole('button', { name: 'Volgende' }).click();

    await expect(page.getByRole('button', { name: 'Passkey aanmaken' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'aanmelden-passkey');
    await page.getByRole('button', { name: 'Passkey aanmaken' }).click();

    await expect(page.getByRole('list', { name: 'Herstelcodes' }).getByRole('listitem')).toHaveCount(10);
    const downloading = page.waitForEvent('download');
    await page.getByRole('button', { name: 'Downloaden' }).click();
    await downloading;
    await page.getByRole('button', { name: 'Verder naar OpenCash' }).click();
    await expect(page.getByRole('heading', { level: 1, name: 'Overzicht' })).toBeVisible();
    await expect(page.getByText(/Jullie aanmelding wordt gecontroleerd/)).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'aanmelden-in-afwachting');
});
