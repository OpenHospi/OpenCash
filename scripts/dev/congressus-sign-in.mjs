// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

// Signs a synthetic demo member in at a Congressus issuer for the opt-in live check
// `congressus_live_signs_in_through_the_demo_issuer` (tests/it/congressus_live.rs), which starts it.
// It opens CONGRESSUS_SIGN_IN_URL, fills the login form with CONGRESSUS_SIGN_IN_USERNAME and
// CONGRESSUS_SIGN_IN_PASSWORD, gives consent when asked, and stops once the browser reaches
// CONGRESSUS_SIGN_IN_REDIRECT. The values come from the environment only; the script prints page
// addresses without their query, takes no trace or screenshot, and never prints a value.
// No specification governs this: our own design.

import { chromium } from 'playwright';

const { CONGRESSUS_SIGN_IN_URL: url, CONGRESSUS_SIGN_IN_USERNAME: username } = process.env;
const { CONGRESSUS_SIGN_IN_PASSWORD: password, CONGRESSUS_SIGN_IN_REDIRECT: redirect } = process.env;
if (!url || !username || !password || !redirect) {
    console.error('congressus-sign-in: the sign-in URL, username, password and redirect must be set');
    process.exit(2);
}

const where = (address) => {
    const parsed = new URL(address);
    return `${parsed.origin}${parsed.pathname}`;
};

const browser = await chromium.launch();
try {
    const page = await browser.newPage();
    await page.goto(url);
    const deadline = Date.now() + 120_000;
    while (!page.url().startsWith(redirect)) {
        if (Date.now() > deadline) {
            throw new Error(`the sign-in stopped at ${where(page.url())}`);
        }
        const secret = page.locator('input[type="password"]:visible');
        if (await secret.count()) {
            const name = page
                .locator('input[type="email"]:visible, input[type="text"]:visible, input[name*="user"]:visible')
                .first();
            await name.fill(username);
            await secret.first().fill(password);
            console.error(`congressus-sign-in: signing in at ${where(page.url())}`);
            await Promise.all([page.waitForLoadState('load'), secret.first().press('Enter')]);
            await page.waitForTimeout(1_000);
            continue;
        }
        const buttons = page.locator('form button[type="submit"]:visible, form input[type="submit"]:visible');
        if (await buttons.count()) {
            const labels = await buttons.evaluateAll((all) =>
                all.map((button) => `${button.textContent ?? ''} ${button.value ?? ''} ${button.name ?? ''}`.trim()),
            );
            const allow = labels.findIndex((label) =>
                /toestaan|autoriseer|authori[sz]e|allow|accept|akkoord|ja\b/i.test(label),
            );
            console.error(`congressus-sign-in: consent at ${where(page.url())}, buttons ${JSON.stringify(labels)}`);
            if (allow < 0) {
                throw new Error('no button that gives consent');
            }
            await Promise.all([page.waitForLoadState('load'), buttons.nth(allow).click()]);
            await page.waitForTimeout(1_000);
            continue;
        }
        await page.waitForTimeout(500);
    }
    console.error('congressus-sign-in: the issuer sent the browser back');
} finally {
    await browser.close();
}
