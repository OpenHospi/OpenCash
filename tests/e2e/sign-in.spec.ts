// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { readFileSync } from 'node:fs';

import { expect, test, type Page } from './test';

import { expectNoAxeViolations } from './axe';
import { chooseLanguage } from './language-menu';
import {
    answered,
    authenticator,
    clickThrough,
    invite,
    recordUnknownSignals,
    screenshot,
    unknownTwin,
} from './session';

/**
 * Records the mediation of every passkey request the page makes, and `<mediation> refused` when one
 * fails, so a test sees the autofill request and knows when it has ended.
 */
async function recordMediation(page: Page) {
    // Kept in sessionStorage, since signing in and out loads the page anew.
    await page.addInitScript(() => {
        const get = navigator.credentials.get.bind(navigator.credentials);
        const record = (entry: string) => {
            const seen: unknown = JSON.parse(sessionStorage.getItem('mediations') ?? '[]');
            sessionStorage.setItem('mediations', JSON.stringify([...(Array.isArray(seen) ? seen : []), entry]));
        };
        navigator.credentials.get = async (options) => {
            const mediation = options?.mediation ?? 'optional';
            record(mediation);
            try {
                return await get(options);
            } catch (error) {
                record(`${mediation} refused`);
                throw error;
            }
        };
    });
    return () => page.evaluate((): string[] => JSON.parse(sessionStorage.getItem('mediations') ?? '[]'));
}

/**
 * Signs out with a passkey that fails user verification, so the e-mail page's autofill request ends
 * refused and the page stays, then lets the passkey verify again.
 */
async function signOutAndStay(
    page: Page,
    key: { verifies: (isUserVerified: boolean) => Promise<unknown> },
    mediations: () => Promise<string[]>,
    menuitem: string,
) {
    const refused = (await mediations()).filter((m) => m === 'conditional refused').length;
    await key.verifies(false);
    await page.getByRole('button', { name: /Sam Proef/ }).click();
    await clickThrough(page.getByRole('menuitem', { name: menuitem, exact: true }));
    await expect(page.getByRole('heading', { level: 1, name: 'Inloggen' })).toBeVisible();
    await expect
        .poll(async () => (await mediations()).filter((m) => m === 'conditional refused').length)
        .toBe(refused + 1);
    await key.verifies(true);
}

test('the server-rendered sign-in screen enables the passkey button once it hydrates', async ({ page }) => {
    test.skip(!process.env.E2E_SSR, 'needs the SSR server, E2E_SSR=1');
    // The server renders without a browser, so it cannot know the browser's passkey support.
    const html = await (await page.request.get('/sign-in')).text();
    expect(html).toContain('Inloggen met passkey');

    await page.goto('/sign-in');
    await expect(page.getByRole('button', { name: 'Inloggen met passkey' })).toBeEnabled();
});

test('a browser without the WebAuthn JSON helpers sees why it cannot sign in with a passkey', async ({ page }) => {
    // Safari before 18.4 lacks them (WebAuthn Level 3, 5.1.9).
    await page.addInitScript(() => {
        Reflect.deleteProperty(PublicKeyCredential, 'parseRequestOptionsFromJSON');
    });
    await page.goto('/sign-in');
    await expect(page.getByRole('button', { name: 'Inloggen met passkey' })).toBeDisabled();
    const why = page.getByRole('button', { name: 'Deze browser kan geen passkeys gebruiken.' });
    await why.hover();
    await expect(page.locator('[data-slot=tooltip-content]')).toContainText('Open deze pagina in een recente browser.');
    await expectNoAxeViolations(page);
});

test('an invited penningmeester enrols a passkey, keeps the codes and signs in again', async ({ page }, testInfo) => {
    test.setTimeout(120_000);
    const { email, link } = invite(testInfo);
    const key = await authenticator(page, { transport: 'internal' });
    const mediations = await recordMediation(page);

    await page.goto(link);
    await expect(page.getByRole('heading', { level: 1, name: 'Maak je passkey aan' })).toBeVisible();
    await expect(page.locator('input[type=password]')).toHaveCount(0);
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, '1-passkey-aanmaken');

    await clickThrough(page.getByRole('button', { name: 'Passkey aanmaken' }));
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
    await expect(page.getByRole('status')).toHaveText('Gedownload.');
    await expect(next).toBeEnabled();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, '2-herstelcodes-gedownload');

    await clickThrough(next);
    await expect(page.getByRole('heading', { level: 1, name: 'Overzicht' })).toBeVisible();
    await expect(page.getByText('Nog geen boekingen')).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, '3-ingelogd');

    // The e-mail page offers the passkey in the field's autofill (conditional mediation). Chrome's
    // virtual authenticator answers that request at once, where a person taps the passkey.
    await page.getByRole('button', { name: /Sam Proef/ }).click();
    await page.getByRole('menuitem', { name: 'Uitloggen', exact: true }).click();
    await expect.poll(mediations).toEqual(['conditional']);
    await expect(page).toHaveURL(/\/home$/);
    await expect(page.getByRole('heading', { level: 1, name: 'Overzicht' })).toBeVisible();

    await signOutAndStay(page, key, mediations, 'Uitloggen');
    await expect(page.getByLabel('E-mailadres')).toHaveAttribute('autocomplete', 'username webauthn');
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, '5-inloggen-e-mail');
    // The button asks for the passkey in the browser's own prompt.
    await clickThrough(page.getByRole('button', { name: 'Inloggen met passkey' }));
    await expect(page.getByRole('heading', { level: 1, name: 'Overzicht' })).toBeVisible();

    // Verder leads to the choice of a passkey or the vereniging's own sign-in.
    await signOutAndStay(page, key, mediations, 'Overal uitloggen');
    await page.getByLabel('E-mailadres').fill(email);
    await clickThrough(page.getByRole('button', { name: 'Verder' }));
    await expect(page).toHaveURL(/\/sign-in\/methods$/);
    await clickThrough(page.getByRole('button', { name: 'Inloggen met passkey' }));
    await expect(page.getByRole('heading', { level: 1, name: 'Overzicht' })).toBeVisible();
});

test('a passkey the server no longer knows is signalled to the browser', async ({ page }, testInfo) => {
    test.setTimeout(120_000);
    const { link } = invite(testInfo);
    const key = await authenticator(page, { transport: 'internal' });
    const signals = await recordUnknownSignals(page);

    await page.goto(link);
    await page.getByRole('button', { name: 'Passkey aanmaken' }).click();
    const downloading = page.waitForEvent('download');
    await page.getByRole('button', { name: 'Downloaden' }).click();
    await downloading;
    await clickThrough(page.getByRole('button', { name: 'Verder naar OpenCash' }));
    await expect(page.getByRole('heading', { level: 1, name: 'Overzicht' })).toBeVisible();

    // The authenticator now holds only a passkey of the same account that OpenCash never stored,
    // as after a reset; the e-mail page's autofill answers with it after signing out.
    const [enrolled] = await key.credentials();
    const { id: unknown, credential: stale } = unknownTwin(enrolled);
    const refused = page
        .getByRole('alert')
        .filter({ hasText: 'OpenCash kent deze passkey niet. Kies een andere passkey.' });
    await key.holdsOnly(stale);
    await page.getByRole('button', { name: /Sam Proef/ }).click();
    await clickThrough(page.getByRole('menuitem', { name: 'Overal uitloggen', exact: true }));
    await expect(page.getByRole('heading', { level: 1, name: 'Inloggen' })).toBeVisible();
    await expect(refused).toBeVisible();
    await expect.poll(signals.last).toBe(unknown);
    await expect.poll(async () => (await key.credentials()).length).toBe(0);
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, '7-passkey-onbekend');

    // The passkey prompt signals it too.
    await signals.clear();
    await key.holdsOnly(stale);
    await page.goto('/sign-in/passkey');
    await page.getByRole('button', { name: 'Inloggen met passkey' }).click();
    await expect(refused).toBeVisible();
    await expect.poll(signals.last).toBe(unknown);
    await expect.poll(async () => (await key.credentials()).length).toBe(0);
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, '7-passkey-onbekend-link');
});

test('a hardware security key enrols and signs in', async ({ page }, testInfo) => {
    test.setTimeout(120_000);
    const { link } = invite(testInfo);
    await authenticator(page, { transport: 'usb' });

    await page.goto(link);
    await clickThrough(page.getByRole('button', { name: 'Passkey aanmaken' }));
    await expect(page.getByRole('heading', { level: 1, name: 'Bewaar je herstelcodes' })).toBeVisible();
    const next = page.getByRole('button', { name: 'Verder naar OpenCash' });
    await expect(next).toBeDisabled();
    await page.context().grantPermissions(['clipboard-read', 'clipboard-write']);
    await page.getByRole('button', { name: 'Kopiëren' }).click();
    await expect(page.getByRole('status')).toHaveText('Gekopieerd.');
    const shown = await page.getByRole('list', { name: 'Herstelcodes' }).getByRole('listitem').allTextContents();
    const copied = await page.evaluate(() => navigator.clipboard.readText());
    expect(copied).toBe(shown.map((code) => code.replaceAll(' ', '')).join('\n'));
    await expect(next).toBeEnabled();
    await next.click();
    // Chrome offers no security key in the autofill, so the e-mail page waits for the address.
    await page.getByRole('button', { name: /Sam Proef/ }).click();
    await clickThrough(page.getByRole('menuitem', { name: 'Uitloggen', exact: true }));
    await expect(page.getByRole('heading', { level: 1, name: 'Inloggen' })).toBeVisible();

    await page.goto('/sign-in/passkey');
    await clickThrough(page.getByRole('button', { name: 'Inloggen met passkey' }));
    await expect(page.getByRole('heading', { level: 1, name: 'Overzicht' })).toBeVisible();
});

test('a passkey prompt that fails says so and lets you try again', async ({ page }, testInfo) => {
    test.setTimeout(120_000);
    const { link } = invite(testInfo);
    const key = await authenticator(page, { transport: 'internal' });
    const mediations = await recordMediation(page);
    await page.goto(link);
    await page.getByRole('button', { name: 'Passkey aanmaken' }).click();
    const downloading = page.waitForEvent('download');
    await page.getByRole('button', { name: 'Downloaden' }).click();
    await downloading;
    await page.getByRole('button', { name: 'Verder naar OpenCash' }).click();
    await signOutAndStay(page, key, mediations, 'Uitloggen');

    await key.verifies(false);
    await page.goto('/sign-in/passkey');
    await page.getByRole('button', { name: 'Inloggen met passkey' }).click();
    await expect(page.getByRole('alert')).toContainText('Het inloggen is afgebroken.');
    await expect(page.getByRole('button', { name: 'Inloggen met passkey' })).toBeEnabled();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, '4-opnieuw-proberen');

    await chooseLanguage(page, 'English');
    await expect(page.getByRole('heading', { level: 1, name: 'Sign in with your passkey' })).toBeVisible();
    await expect(page.getByRole('alert')).toContainText('Signing in was cancelled.');
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, '4-opnieuw-proberen-en');

    await key.verifies(true);
    await clickThrough(page.getByRole('button', { name: 'Sign in with a passkey' }));
    await expect(page.getByRole('heading', { level: 1, name: 'Overview' })).toBeVisible();
});

// NOTE: WebAuthn Level 3, 1.3.4 and 5.6: the browser runs one request at a time, and an aborted
// request lets go some time after the abort; Safari kept the next prompt back until then.
test('the passkey button waits until the autofill request has let go', async ({ page }) => {
    test.setTimeout(120_000);
    const { link } = invite(test.info());
    await authenticator(page, { transport: 'internal' });
    // The autofill request waits for a pick, as with a person, and lets go 300 ms after its abort.
    await page.addInitScript(() => {
        const get = navigator.credentials.get.bind(navigator.credentials);
        let held = false;
        navigator.credentials.get = (options) => {
            if (held) {
                return Promise.reject(new DOMException('A request is already pending.', 'NotAllowedError'));
            }
            if (options?.mediation !== 'conditional') {
                return get(options);
            }
            held = true;
            return new Promise((_, reject) => {
                options.signal?.addEventListener('abort', () =>
                    setTimeout(() => {
                        held = false;
                        reject(new DOMException('Aborted.', 'AbortError'));
                    }, 300),
                );
            });
        };
    });
    await page.goto(link);
    await page.getByRole('button', { name: 'Passkey aanmaken' }).click();
    const downloading = page.waitForEvent('download');
    await page.getByRole('button', { name: 'Downloaden' }).click();
    await downloading;
    await clickThrough(page.getByRole('button', { name: 'Verder naar OpenCash' }));
    await page.getByRole('button', { name: /Sam Proef/ }).click();
    await clickThrough(page.getByRole('menuitem', { name: 'Uitloggen', exact: true }));
    await expect(page.getByRole('heading', { level: 1, name: 'Inloggen' })).toBeVisible();

    await clickThrough(page.getByRole('button', { name: 'Inloggen met passkey' }));
    await expect(page.getByRole('heading', { level: 1, name: 'Overzicht' })).toBeVisible();
});

// NOTE: WebAuthn Level 3, 5.8.4: the hybrid transport is a phone that scans the QR code and acts as
// the key; Chrome's virtual authenticator names it `cable`.
test('a phone as the key (hybrid) enrols and signs in', async ({ page }, testInfo) => {
    test.setTimeout(120_000);
    const { link } = invite(testInfo);
    await authenticator(page, { transport: 'cable' });

    await page.goto(link);
    await clickThrough(page.getByRole('button', { name: 'Passkey aanmaken' }));
    await expect(page.getByRole('heading', { level: 1, name: 'Bewaar je herstelcodes' })).toBeVisible();
    const downloading = page.waitForEvent('download');
    await page.getByRole('button', { name: 'Downloaden' }).click();
    await downloading;
    await page.getByRole('button', { name: 'Verder naar OpenCash' }).click();
    await page.getByRole('button', { name: /Sam Proef/ }).click();
    await clickThrough(page.getByRole('menuitem', { name: 'Uitloggen', exact: true }));
    await expect(page.getByRole('heading', { level: 1, name: 'Inloggen' })).toBeVisible();

    await page.goto('/sign-in/passkey');
    await clickThrough(page.getByRole('button', { name: 'Inloggen met passkey' }));
    await expect(page.getByRole('heading', { level: 1, name: 'Overzicht' })).toBeVisible();
});

test('a user adds a second passkey and removes the first after signing in afresh', async ({ page }, testInfo) => {
    test.setTimeout(120_000);
    const { link } = invite(testInfo);
    const laptop = await authenticator(page, { transport: 'internal' });

    await page.goto(link);
    await page.getByRole('button', { name: 'Passkey aanmaken' }).click();
    const downloading = page.waitForEvent('download');
    await page.getByRole('button', { name: 'Downloaden' }).click();
    await downloading;
    await page.getByRole('button', { name: 'Verder naar OpenCash' }).click();
    await page.getByRole('button', { name: /Sam Proef/ }).click();
    await clickThrough(page.getByRole('menuitem', { name: 'Mijn account' }));
    await expect(page.getByRole('heading', { level: 1, name: 'Mijn account' })).toBeVisible();
    await expect(page.getByRole('heading', { level: 2, name: 'Profiel' })).toBeVisible();
    await clickThrough(page.getByRole('link', { name: 'Passkeys' }));
    const passkeys = page.getByRole('list', { name: 'Passkeys' }).getByRole('listitem');
    await expect(passkeys).toHaveCount(1);
    await expect(passkeys.first()).toContainText('Nog niet gebruikt');
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, '6-passkeys');

    // The laptop signs in afresh, then the phone creates the new passkey. Chrome's virtual
    // authenticators all answer, so the phone arrives as the laptop leaves; a person picks the device
    // in the browser's prompt.
    await page.exposeFunction('phoneArrives', async () => {
        await laptop.remove();
        await authenticator(page, { transport: 'cable' });
    });
    await page.evaluate(() => {
        const create = navigator.credentials.create.bind(navigator.credentials);
        const arrives = (window as unknown as { phoneArrives: () => Promise<void> }).phoneArrives;
        navigator.credentials.create = async (options) => {
            await arrives();
            return create(options);
        };
    });
    // The fresh sign-in and the new passkey take a click each, as Safari asks.
    await page.getByRole('button', { name: 'Passkey toevoegen' }).click();
    const naming = page.getByRole('dialog');
    await expect(naming).toContainText('Log eerst opnieuw in met een passkey die je al hebt.');
    await expect(naming.getByLabel('Naam')).not.toHaveValue('');
    await expectNoAxeViolations(page);
    await naming.getByLabel('Naam').fill('Telefoon');
    await clickThrough(naming.getByRole('button', { name: 'Verder' }));
    await expect(naming.getByLabel('Naam')).toHaveValue('Telefoon');
    await clickThrough(naming.getByRole('button', { name: 'Passkey aanmaken' }));
    await expect(passkeys).toHaveCount(2);
    await expect(passkeys.nth(1)).toContainText('Telefoon');
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, '6-passkeys-toegevoegd');

    // The change points to Sessies, where this browser is the only session.
    await clickThrough(page.getByRole('link', { name: 'Andere sessies beëindigen' }));
    await expect(page.getByText('Je bent alleen hier ingelogd.')).toBeVisible();
    await expect(page.getByRole('button', { name: 'Andere sessies beëindigen' })).toBeHidden();
    await clickThrough(page.getByRole('link', { name: 'Passkeys' }));
    await expect(passkeys).toHaveCount(2);

    await passkeys.nth(1).getByRole('button').click();
    await page.getByRole('menuitem', { name: 'Naam wijzigen' }).click();
    await page.getByRole('dialog').getByLabel('Naam').fill('Mijn telefoon');
    const renamed = answered(page, '/account/passkeys');
    await page.getByRole('dialog').getByRole('button', { name: 'Opslaan' }).click();
    await renamed;
    await expect(passkeys.nth(1)).toContainText('Mijn telefoon');

    await passkeys.first().getByRole('button').click();
    await page.getByRole('menuitem', { name: 'Verwijderen' }).click();
    await expect(page.getByRole('alertdialog')).toContainText('Passkey verwijderen?');
    await expectNoAxeViolations(page);
    await clickThrough(page.getByRole('alertdialog').getByRole('button', { name: 'Verwijderen' }));
    await expect(passkeys).toHaveCount(1);

    // The last one stays.
    await passkeys.first().getByRole('button').click();
    await page.getByRole('menuitem', { name: 'Verwijderen' }).click();
    await clickThrough(page.getByRole('alertdialog').getByRole('button', { name: 'Verwijderen' }));
    await expect(page.getByRole('alert')).toContainText('Je enige passkey kun je niet verwijderen.');
    await expect(passkeys).toHaveCount(1);
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, '6-passkeys-laatste');

    await page.getByRole('button', { name: /Sam Proef/ }).click();
    const signedOut = answered(page, '/sign-in');
    await page.getByRole('menuitem', { name: 'Uitloggen', exact: true }).click();
    await signedOut;
    await expect(page.getByRole('heading', { level: 1, name: 'Inloggen' })).toBeVisible();
    await page.goto('/sign-in/passkey');
    const home = answered(page, '/home');
    await page.getByRole('button', { name: 'Inloggen met passkey' }).click();
    await home;
    await expect(page.getByRole('heading', { level: 1, name: 'Overzicht' })).toBeVisible();
});

test('the sign-in screen answers every address alike and searches the verenigingen by name and plaats', async ({
    page,
}, testInfo) => {
    test.setTimeout(120_000);
    const first = invite(testInfo, { name: 'Studievereniging Eerste' });
    const second = invite(testInfo, { name: 'Studievereniging Tweede', email: first.email });
    const key = await authenticator(page, { transport: 'internal' });
    const mediations = await recordMediation(page);
    // The journeys have no issuer to sign in at, so the list is synthetic; tests/it covers the server.
    await page.route('**/sign-in/verenigingen', (route) =>
        route.request().method() === 'GET'
            ? route.fulfill({
                  json: [
                      { id: 9001, name: 'Studievereniging Proef', city: 'Groningen', logo: '/logos/9001/1' },
                      { id: 9002, name: 'Studentenvereniging Écht', city: 'Enschede', logo: null },
                      { id: 9003, name: 'Sportvereniging Zwolle', city: 'Zwolle', logo: null },
                  ],
              })
            : route.continue(),
    );
    // The approved logo is the fixture's synthetic one.
    await page.route('**/logos/9001/1', async (route) =>
        route.fulfill({
            response: await route.fetch({ url: new URL('/_fixtures/beheer/logos/1', route.request().url()).href }),
        }),
    );
    await page.goto(second.link);
    await page.getByRole('button', { name: 'Passkey aanmaken' }).click();
    const downloading = page.waitForEvent('download');
    await page.getByRole('button', { name: 'Downloaden' }).click();
    await downloading;
    await page.getByRole('button', { name: 'Verder naar OpenCash' }).click();
    await signOutAndStay(page, key, mediations, 'Uitloggen');
    // The autofill of each new sign-in page would answer at once, so the key refuses until the choice.
    await key.verifies(false);

    // An unknown address and an address at two verenigingen land on the same page.
    for (const email of [`niemand.${second.tag}@example.test`, first.email]) {
        await page.goto('/sign-in');
        await page.getByLabel('E-mailadres').fill(email);
        await clickThrough(page.getByRole('button', { name: 'Verder' }));
        await expect(page).toHaveURL(/\/sign-in\/methods$/);
        await expect(page.getByText('Studievereniging Eerste')).toHaveCount(0);
        await expect(page.getByText('Studievereniging Tweede')).toHaveCount(0);
    }
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, '8-inloggen-kiezen');

    await page.getByRole('button', { name: 'Inloggen via je vereniging' }).click();
    const dialog = page.getByRole('dialog');
    await expect(dialog.getByRole('option')).toHaveCount(3);
    await expect(dialog.locator('img[src="/logos/9001/1"]')).toHaveJSProperty('naturalWidth', 256);
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, '8-vereniging-zoeken');
    // The search matches the plaats too, and ignores case and accents.
    await dialog.getByRole('combobox').fill('groningen');
    await expect(dialog.getByRole('option')).toHaveText([/Studievereniging Proef/]);
    await dialog.getByRole('combobox').fill('echt');
    await expect(dialog.getByRole('option')).toHaveText([/Studentenvereniging Écht/]);
    // A search that matches nothing still leaves the listbox an option to read out.
    await dialog.getByRole('combobox').fill('xyz');
    await expect(dialog.getByRole('option', { disabled: true })).toHaveText('Geen vereniging gevonden.');
    await expectNoAxeViolations(page);
    await page.keyboard.press('Escape');

    await key.verifies(true);
    await clickThrough(page.getByRole('button', { name: 'Inloggen met passkey' }));
    await expect(page.getByRole('heading', { level: 1, name: 'Overzicht' })).toBeVisible();
});

/** Accepts the invitation at `link` with a new passkey and keeps the recovery codes. */
async function enrol(page: Page, link: string) {
    await page.goto(link);
    await page.getByRole('button', { name: 'Passkey aanmaken' }).click();
    await page.getByRole('button', { name: 'Downloaden' }).click();
    await clickThrough(page.getByRole('button', { name: 'Verder naar OpenCash' }));
    await expect(page.getByRole('heading', { level: 1, name: 'Overzicht' })).toBeVisible();
}

test('one address at two verenigingen switches between them in the sidebar', async ({ page }, testInfo) => {
    test.setTimeout(120_000);
    const proef = invite(testInfo, { name: 'Studievereniging Proef' });
    const echt = invite(testInfo, { name: 'Studentenvereniging Écht', email: proef.email });
    await authenticator(page, { transport: 'internal' });

    // A fresh browser session for the second invitation, as on another day.
    await enrol(page, echt.link);
    await page.context().clearCookies();
    await enrol(page, proef.link);

    const switcher = page.getByRole('button', { name: /^Studievereniging Proef.*Vereniging wisselen$/ });
    await switcher.click();
    await expect(page.getByRole('menuitem')).toHaveText(['SÉStudentenvereniging Écht', 'SPStudievereniging Proef']);
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, '9-vereniging-wisselen');

    // The first switch asks Écht's own passkey, which the browser answers. The screenshots resize
    // the page, which closes the menu.
    if (!(await page.getByRole('menu').isVisible())) await switcher.click();
    await clickThrough(page.getByRole('menuitem', { name: /Studentenvereniging Écht/ }));
    await clickThrough(page.getByRole('button', { name: 'Inloggen met passkey' }));
    await expect(page.getByRole('button', { name: /^Studentenvereniging Écht.*Vereniging wisselen$/ })).toBeVisible();
    await expect(page.getByRole('heading', { level: 1, name: 'Overzicht' })).toBeVisible();

    // Back to Proef, which this session signed in to already.
    await page.getByRole('button', { name: /^Studentenvereniging Écht.*Vereniging wisselen$/ }).click();
    await clickThrough(page.getByRole('menuitem', { name: /Studievereniging Proef/ }));
    await expect(switcher).toBeVisible();
});

test('a refused passkey of a domain member says why', async ({ page }, testInfo) => {
    await page.goto('/sign-in');
    await expect(page.getByRole('heading', { level: 1, name: 'Inloggen' })).toBeVisible();

    // The fixture refuses as the passkey sign-in does (#1350) and sends the browser back.
    await page.goto('/_fixtures/inloggen/geweigerd', { referer: page.url() });
    await expect(page.getByText('Je vereniging geeft je geen toegang meer.')).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'inloggen-ingetrokken');

    await page.goto('/_fixtures/inloggen/geweigerd?reden=bevestigen', { referer: page.url() });
    await expect(page.getByText('Log eerst in via je vereniging.')).toBeVisible();
    await expectNoAxeViolations(page);
});
