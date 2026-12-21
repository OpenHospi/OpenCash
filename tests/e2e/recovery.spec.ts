// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { authenticator, clickThrough, invite, mailLogEnd, queuedRecoveryCode, screenshot } from './session';

test('a recovery code and the e-mailed code give a lost account a new passkey', async ({
    page: first,
    browser,
}, testInfo) => {
    // One journey at a time reads the recovery code from the shared mail log.
    test.skip(testInfo.project.name !== 'light', 'the mail log tells the codes of two runs apart by order only');
    test.setTimeout(180_000);
    const { email, link } = invite(testInfo);

    // Sam enrols a passkey and keeps the recovery codes.
    await authenticator(first, { transport: 'internal' });
    await first.goto(link);
    await first.getByRole('button', { name: 'Passkey aanmaken' }).click();
    const codes = first.getByRole('list', { name: 'Herstelcodes' }).getByRole('listitem');
    const code = (await codes.first().innerText()).trim();
    await first.getByRole('button', { name: 'Downloaden' }).click();
    await expect(first.getByRole('button', { name: 'Tweede passkey toevoegen' })).toBeEnabled();
    await expectNoAxeViolations(first);
    await screenshot(first, testInfo, 'herstelcodes-tweede-passkey');
    await first.context().clearCookies();

    // With the phone lost, Sam starts again in a new browser.
    const page = await (await browser.newContext({ colorScheme: testInfo.project.use.colorScheme })).newPage();
    await authenticator(page, { transport: 'internal' });
    await page.goto('/sign-in/passkey');
    await clickThrough(page.getByRole('link', { name: 'Passkey kwijt?' }));
    await expect(page.getByRole('heading', { level: 1, name: 'Account herstellen' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'account-herstellen');
    const since = mailLogEnd();
    await page.getByLabel('E-mailadres').fill(email);
    await page.getByLabel('Herstelcode').fill(code);
    await clickThrough(page.getByRole('button', { name: 'Verder' }));

    await expect(page.getByRole('heading', { level: 1, name: 'Vul de code uit je e-mail in' })).toBeVisible();
    const emailed = await queuedRecoveryCode(since);
    await page.getByLabel('Code uit de e-mail').fill(emailed === '000000' ? '111111' : '000000');
    await clickThrough(page.getByRole('button', { name: 'Verder' }));
    await expect(page.getByText('Deze code klopt niet.')).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'herstel-code-uit-e-mail');
    await page.getByLabel('Code uit de e-mail').fill(emailed);
    await clickThrough(page.getByRole('button', { name: 'Verder' }));

    await expect(page.getByRole('heading', { level: 1, name: 'Maak een nieuwe passkey aan' })).toBeVisible();
    await expectNoAxeViolations(page);
    await clickThrough(page.getByRole('button', { name: 'Passkey aanmaken' }));
    await expect(page).toHaveURL(/\/account\/passkeys$/);
    await expect(page.getByRole('link', { name: 'Andere sessies beëindigen' })).toBeVisible();
    await expectNoAxeViolations(page);
});

test('the sign-in screen and the method choice link to account recovery', async ({ page }, testInfo) => {
    await page.goto('/sign-in');
    await expect(page.getByRole('link', { name: 'Passkey kwijt?' })).toHaveAttribute('href', '/recovery');
    await expectNoAxeViolations(page);

    await page.getByLabel('E-mailadres').fill(`niemand.${testInfo.project.name}@example.test`);
    await clickThrough(page.getByRole('button', { name: 'Verder' }));
    await expect(page).toHaveURL(/\/sign-in\/methods$/);
    await expectNoAxeViolations(page);
    await clickThrough(page.getByRole('link', { name: 'Passkey kwijt?' }));
    await expect(page.getByRole('heading', { level: 1, name: 'Account herstellen' })).toBeVisible();
});
