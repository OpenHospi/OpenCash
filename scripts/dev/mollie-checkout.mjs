// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

// Gives a Mollie test-mode payment its final status at the test checkout, for the opt-in live check
// `a_test_payment_reads_back_in_each_final_status` (tests/it/mollie_live.rs), which starts it. It
// opens MOLLIE_CHECKOUT_URL, picks a bank when the iDEAL checkout asks for one, picks the status
// MOLLIE_CHECKOUT_STATUS (paid, failed, canceled or expired) and stops once the browser heads for
// MOLLIE_CHECKOUT_REDIRECT, which it never loads. It prints page addresses without their query and
// the labels it sees, takes no trace or screenshot, and never prints a key.
// No specification governs this: our own design.

import { chromium } from 'playwright';

const { MOLLIE_CHECKOUT_URL: url, MOLLIE_CHECKOUT_STATUS: status, MOLLIE_CHECKOUT_REDIRECT: redirect } = process.env;
if (!url || !status || !redirect) {
    console.error('mollie-checkout: the checkout URL, status and redirect must be set');
    process.exit(2);
}

// The statuses as the Dutch test checkout names them.
const LABELS = { paid: 'Betaald', failed: 'Mislukt', canceled: 'Geannuleerd', expired: 'Verlopen' };
if (!LABELS[status]) {
    console.error(`mollie-checkout: no status ${status}`);
    process.exit(2);
}

const where = (address) => {
    const parsed = new URL(address);
    return `${parsed.origin}${parsed.pathname}`;
};

const browser = await chromium.launch();
try {
    const page = await browser.newPage({ locale: 'nl-NL' });
    let done = false;
    page.on('request', (request) => {
        if (request.url().startsWith(redirect)) done = true;
    });
    await page.route(`${redirect}**`, (route) => route.abort());
    await page.goto(url);
    const deadline = Date.now() + 90_000;
    while (!done) {
        if (Date.now() > deadline) {
            throw new Error(`the checkout stopped at ${where(page.url())}`);
        }
        if (new URL(page.url()).pathname.endsWith('/test-mode')) {
            await page.getByText(LABELS[status], { exact: true }).first().click();
            console.error(`mollie-checkout: status ${status} at ${where(page.url())}`);
            await page.waitForTimeout(1_000);
            const next = page.getByRole('button', { name: /ga verder/i });
            if (!done && (await next.count())) {
                await next.first().click();
            }
            await page.waitForTimeout(2_000);
            continue;
        }
        const labels = await page
            .locator('button:visible, [role="radio"]:visible, label:visible, a:visible')
            .evaluateAll((all) => all.map((element) => element.textContent?.trim()).filter(Boolean));
        console.error(`mollie-checkout: at ${where(page.url())}, labels ${JSON.stringify(labels.slice(0, 30))}`);
        // A test payment by iDEAL asks for a bank first; any bank leads to the status page.
        const bank = page.getByText('ING', { exact: true });
        if (new URL(page.url()).pathname.includes('/select-issuer/') && (await bank.count())) {
            await bank.first().click();
            await page.waitForTimeout(2_000);
            continue;
        }
        await page.waitForTimeout(1_000);
    }
    console.error(`mollie-checkout: the checkout sent the browser back with status ${status}`);
} finally {
    await browser.close();
}
