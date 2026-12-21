// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { spawnSync } from 'node:child_process';
import { appendFileSync, readFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';

import { expect, test } from './test';

import { expectNoAxeViolations } from './axe';
import { authenticator, clickThrough, mailLogEnd, screenshot } from './session';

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

test('a new vereniging signs up through the wizard and waits for the review', async ({ page }, testInfo) => {
    test.setTimeout(180_000);
    const email = `pen-${testInfo.project.name}-${Date.now()}@example.test`;
    const name = `Dispuut Proef ${testInfo.project.name} ${Date.now()}`;
    const key = await authenticator(page, { transport: 'internal' });
    const progress = (step: number) => page.getByRole('progressbar', { name: `Stap ${step} van 3` });

    await page.goto('/aanmelden');
    await expect(page.getByRole('heading', { level: 1, name: 'Vind je vereniging' })).toBeVisible();
    await expect(progress(1)).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'aanmelden-kvk');
    await clickThrough(page.getByRole('button', { name: 'Verder zonder KvK-nummer' }));

    await expect(page.getByRole('heading', { level: 1, name: 'Over jullie vereniging' })).toBeVisible();
    await expect(page).toHaveURL(/\/aanmelden\/vereniging$/);
    await expect(progress(2)).toBeVisible();
    await page.getByLabel('Naam van de vereniging').fill(name);
    await page.getByLabel('Plaats').fill('Utrecht');
    await page.getByLabel('Korte omschrijving').fill('Dispuut van 24 leden.');
    await page.getByLabel('Openbare link').fill('http://dispuut.example.org');
    const date = page.getByRole('button', { name: 'Begin van het boekjaar' });
    await date.click();
    await page
        .getByRole('grid')
        .getByRole('button', { name: /^\D*1\b/ })
        .first()
        .click();
    await expect(date).not.toHaveText('Kies een datum');
    await page.getByRole('radio', { name: 'Nee' }).click();
    await page.getByLabel('Algemeen e-mailadres van de vereniging').fill('bestuur@example.test');
    // The activeringsgrens has no default: € 450 is only the placeholder, and the field may stay empty.
    await expect(page.getByRole('textbox', { name: /Vanaf welk bedrag activeren jullie/ })).toHaveValue('');
    // The server names each field to fix; fixing one clears only its own error.
    await clickThrough(page.getByRole('button', { name: 'Volgende' }));
    const kindError = page.getByText('Kies de soort vereniging.');
    const linkError = page.getByText('Vul een openbare link in die met https:// begint.');
    await expect(kindError).toBeVisible();
    await expect(linkError).toBeVisible();
    await expectNoAxeViolations(page);
    await page.getByRole('combobox', { name: 'Soort vereniging' }).click();
    await page.getByRole('option', { name: 'Studentenvereniging' }).click();
    await expect(kindError).toBeHidden();
    await expect(page.getByRole('combobox', { name: 'Soort vereniging' })).not.toHaveAttribute('aria-invalid');
    await expect(linkError).toBeVisible();
    await page.getByLabel('Openbare link').fill('https://dispuut.example.org');
    await expect(linkError).toBeHidden();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'aanmelden-vereniging');
    await clickThrough(page.getByRole('button', { name: 'Volgende' }));

    await expect(page.getByRole('heading', { level: 1, name: 'Jouw account' })).toBeVisible();
    await expect(progress(3)).toBeVisible();
    // Back and forward keep what step 2 holds.
    await page.goBack();
    await expect(page.getByLabel('Naam van de vereniging')).toHaveValue(name);
    const fresh = page.waitForResponse((response) => response.url().endsWith('/aanmelden/account'));
    await page.goForward();
    await fresh;
    await expect(page.getByRole('heading', { level: 1, name: 'Jouw account' })).toBeVisible();
    // AVG art. 21 lid 4: the right to object stands apart from the rest.
    await expect(page.getByText('Je mag bezwaar maken tegen dit gebruik van je gegevens: mail')).toBeVisible();
    await expect(page.getByRole('link', { name: 'privacy@opencash.nl' })).toHaveAttribute(
        'href',
        'mailto:privacy@opencash.nl',
    );
    await page.getByLabel('Naam', { exact: true }).fill('Pen Proef');
    await page.getByLabel('E-mailadres').fill(email);
    await page.getByRole('combobox', { name: 'Jouw rol in het bestuur' }).click();
    await page.getByRole('option', { name: 'Penningmeester' }).click();
    await clickThrough(page.getByRole('button', { name: 'Volgende' }));
    const acceptError = page.getByText('Bevestig dat je bevoegd bent');
    await expect(acceptError).toBeVisible();
    const accept = page.getByRole('checkbox', { name: /Ik ben bevoegd de vereniging hierin te vertegenwoordigen/ });
    await accept.check();
    await expect(acceptError).toBeHidden();
    await expect(accept).not.toHaveAttribute('aria-invalid');
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'aanmelden-account');
    const since = mailLogEnd();
    await clickThrough(page.getByRole('button', { name: 'Volgende' }));

    await expect(page.getByRole('heading', { level: 1, name: 'Code invullen' })).toBeVisible();
    const code = await queuedSignupCode(email, since);
    await page.getByLabel('Code uit de e-mail').fill(code === '000000' ? '111111' : '000000');
    await clickThrough(page.getByRole('button', { name: 'Volgende' }));
    await expect(page.getByText('Deze code klopt niet.')).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'aanmelden-code');
    await page.getByLabel('Code uit de e-mail').fill(code);
    await clickThrough(page.getByRole('button', { name: 'Volgende' }));

    await expect(page.getByRole('button', { name: 'Passkey aanmaken' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'aanmelden-passkey');
    // A cancelled prompt says so and leaves the button to try again.
    await key.verifies(false);
    await page.getByRole('button', { name: 'Passkey aanmaken' }).click();
    await expect(page.getByRole('alert')).toHaveText('Het aanmaken is afgebroken.');
    await key.verifies(true);
    // The page opened again in another tab takes a new challenge, so the server refuses the answer to
    // this one; the refusal brings a new challenge and stays in view.
    const other = await page.context().newPage();
    await other.goto('/aanmelden/passkey');
    await other.close();
    const refused = page.waitForResponse(
        (response) => response.url().endsWith('/aanmelden/passkey') && response.request().method() === 'POST',
    );
    await page.getByRole('button', { name: 'Passkey aanmaken' }).click();
    await refused;
    // Every request the refusal starts has ended, and the message is still there.
    await page.waitForLoadState('networkidle');
    await expect(page.getByRole('alert')).toHaveText('Deze passkey werd niet geaccepteerd. Probeer het opnieuw.');
    await expect(page.getByRole('button', { name: 'Passkey aanmaken' })).toBeEnabled();
    await clickThrough(page.getByRole('button', { name: 'Passkey aanmaken' }));

    await expect(page.getByRole('list', { name: 'Herstelcodes' }).getByRole('listitem')).toHaveCount(10);
    const downloading = page.waitForEvent('download');
    await page.getByRole('button', { name: 'Downloaden' }).click();
    await downloading;
    await clickThrough(page.getByRole('button', { name: 'Verder naar OpenCash' }));
    await expect(page.getByRole('heading', { level: 1, name: 'Overzicht' })).toBeVisible();
    await expect(page.getByText(/Jullie aanmelding wordt gecontroleerd/)).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'aanmelden-in-afwachting');
});

test('a KvK number that is no number stays on step 1', async ({ page }) => {
    await page.goto('/aanmelden');
    const field = page.getByLabel('KvK-nummer');
    await field.fill('1234');
    // The browser's own check stops a short number first; the server's check is the one under test.
    await field.evaluate((input) => input.closest('form')?.setAttribute('novalidate', ''));
    await clickThrough(page.getByRole('button', { name: 'Zoeken' }));
    await expect(page.getByText('Vul een KvK-nummer van 8 cijfers in.')).toBeVisible();
    await expect(page).toHaveURL(/\/aanmelden$/);
    await expectNoAxeViolations(page);
});

test('the in-use page points to the penningmeester, sign-in and a takeover request', async ({ page }, testInfo) => {
    await page.goto('/aanmelden/in-gebruik');
    await expect(page.getByRole('heading', { level: 1, name: 'Jullie vereniging gebruikt OpenCash al' })).toBeVisible();
    await expect(page.getByRole('link', { name: 'Inloggen' })).toHaveAttribute('href', '/sign-in');
    await expect(page.getByRole('link', { name: 'Overname aanvragen' })).toHaveAttribute('href', '/overname');
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'aanmelden-in-gebruik');
});
