// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

// The passkey buttons in every state a browser can put them in, with navigator.credentials stubbed,
// so the journeys run in WebKit too, which has no virtual authenticator.

import { expect, test, type Page } from './test';

import { expectNoAxeViolations } from './axe';
import { invite } from './session';

/** What the stubbed browser does with the next requests: reject with an error of that name, or `hang`. */
type Plan = string[];

/** Replaces navigator.credentials with a stub that follows `window.plan` and logs each request. */
async function stubPasskeys(page: Page) {
    await page.addInitScript(() => {
        const w = window as unknown as { plan: string[]; requests: string[] };
        w.plan = [];
        w.requests = [];
        const answer = (kind: string, options?: CredentialRequestOptions) => {
            if (options?.mediation === 'conditional') {
                return new Promise<null>(() => undefined);
            }
            const step = w.plan.shift() ?? 'hang';
            w.requests.push(kind);
            return new Promise<null>((_, reject) => {
                options?.signal?.addEventListener('abort', () => {
                    w.requests.push(`${kind} aborted`);
                    reject(new DOMException('Aborted.', 'AbortError'));
                });
                if (step !== 'hang') {
                    reject(new DOMException('Refused.', step));
                }
            });
        };
        // WebKit on Linux ships no WebAuthn, so the stub brings the parts the page reads.
        Object.defineProperty(window, 'PublicKeyCredential', {
            value: {
                parseCreationOptionsFromJSON: (options: unknown) => options,
                parseRequestOptionsFromJSON: (options: unknown) => options,
                isConditionalMediationAvailable: () => Promise.resolve(false),
            },
        });
        Object.defineProperty(navigator, 'credentials', {
            value: {
                get: (o: CredentialRequestOptions) => answer('get', o),
                create: (o: CredentialCreationOptions) => answer('create', o),
            },
        });
    });
}

const plan = (page: Page, steps: Plan) =>
    page.evaluate((steps) => ((window as unknown as { plan: Plan }).plan = steps), steps);
const requests = (page: Page) => page.evaluate(() => (window as unknown as { requests: string[] }).requests);

test('the sign-in passkey page waits for a click and names each refusal', async ({ page }) => {
    await stubPasskeys(page);
    await page.goto('/sign-in/passkey');
    const button = page.getByRole('button', { name: 'Inloggen met passkey' });
    await expect(button).toBeEnabled();
    await expect(page.getByRole('alert')).toHaveCount(0);
    expect(await requests(page)).toEqual([]);

    const messages: [string, string][] = [
        ['NotAllowedError', 'Het inloggen is afgebroken.'],
        ['SecurityError', 'Je browser staat een passkey op dit adres niet toe.'],
        ['NotSupportedError', 'Dit apparaat kan deze passkey niet maken. Kies een ander apparaat.'],
        ['InvalidStateError', 'Het inloggen is afgebroken.'],
    ];
    for (const [name, message] of messages) {
        await plan(page, [name]);
        await button.click();
        await expect(page.getByRole('alert')).toHaveText(message);
        await expect(button).toBeEnabled();
    }
    await expectNoAxeViolations(page);
});

test('a prompt that never opens can be started again, and ends with a message', async ({ page }) => {
    await stubPasskeys(page);
    // A short timeout of the challenge, so the watchdog fires within the test.
    await page.route('**/sign-in/passkey', async (route) => {
        const response = await route.fetch();
        const body = (await response.text()).replace(/"timeout":\d+/, '"timeout":1000');
        await route.fulfill({ response, body });
    });
    await page.goto('/sign-in/passkey');
    const button = page.getByRole('button', { name: 'Inloggen met passkey' });
    await plan(page, ['hang', 'hang']);
    await button.click();
    await expect(button).toBeEnabled();
    await button.click();
    await expect.poll(() => requests(page)).toEqual(['get', 'get aborted', 'get']);
    await expect(page.getByRole('alert')).toHaveText('Je passkey gaf geen antwoord. Probeer het opnieuw.', {
        timeout: 15_000,
    });
});

test('leaving the page ends its prompt, and the page asks afresh after going back', async ({ page }) => {
    await stubPasskeys(page);
    await page.goto('/sign-in/passkey');
    await plan(page, ['hang', 'NotAllowedError']);
    await page.getByRole('button', { name: 'Inloggen met passkey' }).click();
    await page.getByRole('link', { name: 'Ander e-mailadres' }).click();
    await expect(page).toHaveURL(/\/sign-in$/);
    expect(await requests(page)).toEqual(['get', 'get aborted']);

    const fresh = page.waitForResponse(
        (response) => new URL(response.url()).pathname === '/sign-in/passkey' && response.request().method() === 'GET',
    );
    await page.goBack();
    await fresh;
    await page.getByRole('button', { name: 'Inloggen met passkey' }).click();
    await expect(page.getByRole('alert')).toHaveText('Het inloggen is afgebroken.');
});

test('a new passkey names a refusal of the authenticator', async ({ page }, testInfo) => {
    const { link } = invite(testInfo);
    await stubPasskeys(page);
    await page.goto(link);
    const button = page.getByRole('button', { name: 'Passkey aanmaken' });
    for (const [name, message] of [
        ['NotAllowedError', 'Het aanmaken is afgebroken.'],
        ['InvalidStateError', 'Dit apparaat heeft deze passkey al. Log ermee in of kies een ander apparaat.'],
    ]) {
        await plan(page, [name]);
        await button.click();
        await expect(page.getByRole('alert')).toHaveText(message);
        await expect(button).toBeEnabled();
    }
});

test('the server-rendered passkey button shows it waits until the page is ready', async ({ page }) => {
    test.skip(!process.env.E2E_SSR, 'needs the SSR server, E2E_SSR=1');
    // The server cannot know the browser's passkey support, so its button waits, and says so.
    const html = await (await page.request.get('/sign-in/passkey')).text();
    const button = /<button[^>]*>(?:(?!<\/button>).)*Inloggen met passkey/s.exec(html)?.[0] ?? '';
    expect(button).toContain('disabled=""');
    expect(button).toContain('aria-busy="true"');
});
