// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, type Page, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { answered, authenticator, clickThrough, invite, screenshot } from './session';

test('the penningmeester chooses how members sign in and sees only the steps of that choice', async ({
    page,
}, testInfo) => {
    test.setTimeout(120_000);
    const { link } = invite(testInfo);
    await authenticator(page, { transport: 'internal' });

    await page.goto(link);
    await page.getByRole('button', { name: 'Passkey aanmaken' }).click();
    await page.getByRole('button', { name: 'Downloaden' }).click();
    await page.getByRole('button', { name: 'Verder naar OpenCash' }).click();
    await page.getByRole('link', { name: 'Instellingen' }).click();
    const settings = answered(page, '/settings/sign-in');
    await page.getByRole('link', { name: 'Inloggen' }).click();
    await settings;

    // Without an issuer the page asks the one question, and offers no domains.
    await expect(page.getByRole('heading', { level: 3, name: 'Hoe loggen leden in?' })).toBeVisible();
    await expect(page.getByRole('radio', { name: /Alleen passkeys/ })).toBeChecked();
    await expect(page.getByRole('heading', { name: 'Domeinen' })).toHaveCount(0);
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'inloggen');

    // Congressus asks its website, never a domain.
    await page.getByRole('radio', { name: /Congressus/ }).click();
    await expect(page.getByRole('textbox', { name: 'Adres van je Congressus-website' })).toBeVisible();
    await expect(page.getByRole('textbox', { name: 'Redirect-URI' })).toHaveValue(/\/sign-in\/issuer\/callback$/);
    await expect(page.getByRole('heading', { name: 'Domeinen' })).toHaveCount(0);
    await expectNoAxeViolations(page);

    // Microsoft asks the tenant, Google no address at all.
    await page.getByRole('radio', { name: /Microsoft 365/ }).click();
    await expect(page.getByRole('textbox', { name: 'Directory-ID (tenant)' })).toBeVisible();
    await page.getByRole('radio', { name: /Google Workspace/ }).click();
    await expect(page.getByLabel('Client ID')).toBeVisible();
    await expect(page.getByRole('textbox', { name: /Adres|Issuer-URL|Directory/ })).toHaveCount(0);

    // An issuer on a host that does not resolve cannot be reached, and nothing is stored.
    await page.getByRole('radio', { name: /Andere OpenID Connect/ }).click();
    await page.getByRole('textbox', { name: 'Issuer-URL' }).fill('https://leden.example.invalid');
    await page.getByLabel('Client ID').fill('opencash-app');
    await page.getByLabel('Client secret').fill('synthetic-secret');
    const refused = answered(page, '/settings/sign-in');
    await page.getByRole('button', { name: 'Opslaan', exact: true }).click();
    await refused;
    await expect(page.getByText('De uitgever is niet bereikbaar')).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'inloggen-onbereikbaar');

    // The same page in dark mode.
    await page.emulateMedia({ colorScheme: 'dark' });
    await page.reload();
    await page.getByRole('radio', { name: /Microsoft 365/ }).click();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'inloggen-donker');
});

for (const state of ['congressus', 'microsoft', 'ongetest']) {
    for (const colorScheme of ['light', 'dark'] as const) {
        test(`Inloggen with ${state} shows its state at a glance in ${colorScheme} mode`, async ({ page }) => {
            await page.emulateMedia({ colorScheme });
            await page.goto(`/_fixtures/instellingen/inloggen?state=${state}`);
            await expect(page.getByRole('heading', { level: 3, name: 'Hoe loggen leden in?' })).toHaveCount(0);
            await expect(page.getByRole('heading', { name: 'Domeinen' })).toHaveCount(state === 'congressus' ? 0 : 1);
            await expect(
                page.getByText(state === 'ongetest' ? 'Nog niet getest' : 'Werkt', { exact: true }),
            ).toBeVisible();
            await expectNoAxeViolations(page);
        });
    }
}

test('a sign-in through the issuer that was not started here lands on the sign-in page with the reason', async ({
    page,
}, testInfo) => {
    await page.goto('/sign-in/issuer/callback?code=c&state=forged');

    await expect(page).toHaveURL(/\/sign-in$/);
    await expect(page.getByText('Inloggen via je vereniging is niet gelukt.')).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'inloggen-uitgever-geweigerd');
});

/**
 * Serves the passkeys page as a user without a passkey who signs in through the issuer sees it. The
 * journeys have no issuer to sign in at, so the browser rewrites the props of a passkey user's page.
 */
async function asIssuerUser(page: Page, reauthenticated: boolean, handover = false) {
    await page.route('**/account/passkeys', async (route) => {
        if (route.request().resourceType() !== 'document') {
            return route.continue();
        }
        const response = await route.fetch();
        const body = (await response.text()).replace(
            /(<script data-page="app" type="application\/json">)(.*?)(<\/script>)/s,
            (_, open: string, json: string, close: string) => {
                const data = JSON.parse(json) as { props: Record<string, unknown> };
                data.props = { ...data.props, passkeys: [], confirm: null, issuer: { reauthenticated, handover } };
                return `${open}${JSON.stringify(data).replaceAll('</', '<\\/')}${close}`;
            },
        );
        await route.fulfill({ response, body });
    });
}

test('a user without a passkey who signs in through the issuer signs in there again first', async ({
    page,
}, testInfo) => {
    test.setTimeout(120_000);
    const { link } = invite(testInfo);
    await authenticator(page, { transport: 'internal' });
    await page.goto(link);
    await page.getByRole('button', { name: 'Passkey aanmaken' }).click();
    await page.getByRole('button', { name: 'Downloaden' }).click();
    await clickThrough(page.getByRole('button', { name: 'Verder naar OpenCash' }));
    await expect(page.getByRole('heading', { level: 1, name: 'Overzicht' })).toBeVisible();

    await asIssuerUser(page, false);
    await page.goto('/account/passkeys');
    await page.getByRole('button', { name: 'Passkey toevoegen' }).click();
    const dialog = page.getByRole('dialog');
    await expect(dialog).toContainText('Log eerst opnieuw in via je vereniging.');
    await expect(dialog.getByRole('textbox')).toHaveCount(0);
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'passkey-eerst-uitgever');

    // Back from the issuer, the dialog asks the name of the first passkey at once.
    await page.unrouteAll();
    await asIssuerUser(page, true);
    await page.goto('/account/passkeys');
    await expect(page.getByRole('dialog').getByRole('textbox', { name: 'Naam' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'passkey-na-uitgever');
});

test('a refused second factor after the issuer shows the refusal and waits for a new try', async ({
    page,
}, testInfo) => {
    await authenticator(page, { transport: 'internal' });
    // The journeys have no issuer to sign in at, so the passkey page carries the refusal flash the
    // second-factor step sets.
    await page.route('**/sign-in/passkey', async (route) => {
        const response = await route.fetch();
        const body = (await response.text()).replace(
            /(<script data-page="app" type="application\/json">)(.*?)(<\/script>)/s,
            (_, open: string, json: string, close: string) => {
                const data = JSON.parse(json) as { flash: Record<string, unknown> };
                data.flash = { ...data.flash, secondFactor: 'refused' };
                return `${open}${JSON.stringify(data).replaceAll('</', '<\\/')}${close}`;
            },
        );
        await route.fulfill({ response, body });
    });
    await page.goto('/sign-in/passkey');

    await expect(page.getByText('Deze passkey werd niet geaccepteerd. Probeer het opnieuw.')).toBeVisible();
    await expect(page.getByRole('button', { name: 'Opnieuw proberen' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'tweede-factor-geweigerd');
});

/** Serves the page at `path` with `props` laid over the ones the server sent. */
async function withProps(page: Page, path: string, props: Record<string, unknown>) {
    await page.route(`**${path}`, async (route) => {
        if (route.request().resourceType() !== 'document') {
            return route.continue();
        }
        const response = await route.fetch();
        const body = (await response.text()).replace(
            /(<script data-page="app" type="application\/json">)(.*?)(<\/script>)/s,
            (_, open: string, json: string, close: string) => {
                const data = JSON.parse(json) as { props: Record<string, unknown> };
                data.props = { ...data.props, ...props };
                return `${open}${JSON.stringify(data).replaceAll('</', '<\\/')}${close}`;
            },
        );
        await route.fulfill({ response, body });
    });
}

test('the penningmeester switches the IBAN prefill and a member finds the IBAN in the form', async ({
    page,
}, testInfo) => {
    test.setTimeout(120_000);
    const { link } = invite(testInfo);
    await authenticator(page, { transport: 'internal' });
    await page.goto(link);
    await page.getByRole('button', { name: 'Passkey aanmaken' }).click();
    await page.getByRole('button', { name: 'Downloaden' }).click();
    await clickThrough(page.getByRole('button', { name: 'Verder naar OpenCash' }));
    await expect(page.getByRole('heading', { level: 1, name: 'Overzicht' })).toBeVisible();

    // The journeys have no issuer to connect, so the page is served as with a Congressus issuer.
    await withProps(page, '/settings/sign-in', {
        issuer: {
            provider: 'congressus',
            issuer: 'https://leden.example.test',
            clientId: 'opencash-app',
            prefillIban: false,
            refreshTokens: null,
            confirmed: true,
            vouchesEmail: false,
        },
        members: { key: true, signIn: true, users: 12 },
    });
    await page.goto('/settings/sign-in');
    const prefill = page.getByRole('switch', { name: 'IBAN invullen bij declaraties' });
    await expect(prefill).not.toBeChecked();
    await expect(
        page.getByText('Zet eerst in je Congressus-app de scope bank aan bij Maximum access scope.'),
    ).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'inloggen-iban');

    // A synthetic IBAN, the example of Congressus kennisbank 2637210.
    await withProps(page, '/declaraties', {
        prefill: { iban: 'NL91ABNA0417164300', holder: 'Sam Proef' },
        previous: null,
    });
    await page.goto('/declaraties');
    await page.getByRole('button', { name: 'Nieuwe declaratie' }).click();
    const dialog = page.getByRole('dialog');
    await expect(dialog.getByRole('textbox', { name: 'IBAN' })).toHaveValue('NL91ABNA0417164300');
    await expect(dialog.getByRole('textbox', { name: 'Naam rekeninghouder' })).toHaveValue('Sam Proef');
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'declaratie-iban-uit-congressus');
});

test('the issuer settings name the refresh token step and warn when the issuer gave none', async ({
    page,
}, testInfo) => {
    test.setTimeout(120_000);
    const { link } = invite(testInfo);
    await authenticator(page, { transport: 'internal' });
    await page.goto(link);
    await page.getByRole('button', { name: 'Passkey aanmaken' }).click();
    await page.getByRole('button', { name: 'Downloaden' }).click();
    await clickThrough(page.getByRole('button', { name: 'Verder naar OpenCash' }));
    await expect(page.getByRole('heading', { level: 1, name: 'Overzicht' })).toBeVisible();

    await page.goto('/settings/sign-in');
    await page.getByRole('radio', { name: /Congressus/ }).click();
    await expect(page.getByText('Zet in je Congressus-app Refresh token toestaan aan.')).toBeVisible();
    await page.getByRole('radio', { name: /Andere OpenID Connect/ }).click();
    await expect(page.getByText('Zet in je Congressus-app Refresh token toestaan aan.')).toHaveCount(0);

    // The journeys have no issuer to sign in at, so the page is served as after a sign-in without one.
    await withProps(page, '/settings/sign-in', {
        issuer: {
            provider: 'congressus',
            issuer: 'https://leden.example.test',
            clientId: 'opencash-app',
            prefillIban: false,
            refreshTokens: false,
            confirmed: true,
            vouchesEmail: false,
        },
        members: { key: true, signIn: true, users: 12 },
    });
    await page.goto('/settings/sign-in');
    await expect(
        page.getByText('Congressus gaf bij de laatste inlog geen refresh token.', { exact: false }),
    ).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'inloggen-geen-refresh-token');
});

test('an invitation offers the issuer next to the passkey, and an uninvited sign-in is told to ask', async ({
    page,
}, testInfo) => {
    const { link } = invite(testInfo);
    await authenticator(page, { transport: 'internal' });
    // The journeys have no issuer to sign in at, so the page carries the button a connected issuer gives.
    await withProps(page, '/invitations/**', {
        issuer: { kind: 'congressus', action: '/invitations/0/issuer' },
    });
    await page.goto(link);
    await expect(page.getByRole('button', { name: 'Passkey aanmaken' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Inloggen met Congressus' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'uitnodiging-congressus');

    await page.unrouteAll();
    await page.route('**/sign-in', async (route) => {
        if (route.request().resourceType() !== 'document') {
            return route.continue();
        }
        const response = await route.fetch();
        const body = (await response.text()).replace(
            /(<script data-page="app" type="application\/json">)(.*?)(<\/script>)/s,
            (_, open: string, json: string, close: string) => {
                const data = JSON.parse(json) as { flash: Record<string, unknown> };
                data.flash = { ...data.flash, issuer: 'not_invited' };
                return `${open}${JSON.stringify(data).replaceAll('</', '<\\/')}${close}`;
            },
        );
        await route.fulfill({ response, body });
    });
    await page.goto('/sign-in');
    await expect(page.getByText('Je hebt nog geen toegang.', { exact: false })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'inloggen-geen-uitnodiging');
});

test('a one-factor role holder without a passkey is told to add one and can go back', async ({ page }, testInfo) => {
    test.setTimeout(120_000);
    const { link } = invite(testInfo);
    await authenticator(page, { transport: 'internal' });
    await page.goto(link);
    await page.getByRole('button', { name: 'Passkey aanmaken' }).click();
    await page.getByRole('button', { name: 'Downloaden' }).click();
    await clickThrough(page.getByRole('button', { name: 'Verder naar OpenCash' }));
    await expect(page.getByRole('heading', { level: 1, name: 'Overzicht' })).toBeVisible();

    // The journeys have no issuer to sign in at, so the page is served as a role page sends it.
    await withProps(page, '/account/passkeys', { roleNeedsPasskey: true });
    await page.goto('/account/passkeys');
    await expect(
        page.getByText('Voor de pagina’s van je rol heb je een passkey nodig. Voeg er een toe.'),
    ).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'passkey-voor-rol');
    await clickThrough(page.getByRole('link', { name: 'Terug naar je declaraties' }));
    await expect(page).toHaveURL(/\/declaraties$/);
});

test('a passkey user sees the issuer link under the passkeys, open and then linked', async ({ page }, testInfo) => {
    test.setTimeout(120_000);
    const { link } = invite(testInfo);
    await authenticator(page, { transport: 'internal' });
    await page.goto(link);
    await page.getByRole('button', { name: 'Passkey aanmaken' }).click();
    await page.getByRole('button', { name: 'Downloaden' }).click();
    await clickThrough(page.getByRole('button', { name: 'Verder naar OpenCash' }));
    await expect(page.getByRole('heading', { level: 1, name: 'Overzicht' })).toBeVisible();

    // The journeys have no issuer to sign in at, so the page is served as a vereniging with one sends it.
    await withProps(page, '/account/passkeys', { issuerLink: 'open' });
    await page.goto('/account/passkeys');
    await expect(page.getByText('Inloggen via je vereniging')).toBeVisible();
    await expect(page.getByRole('button', { name: 'Koppelen' })).toBeEnabled();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'passkey-koppelen');

    await page.unrouteAll();
    await withProps(page, '/account/passkeys', { issuerLink: 'linked' });
    await page.goto('/account/passkeys');
    await expect(page.getByText('Gekoppeld', { exact: true })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Koppelen' })).toHaveCount(0);
    await expectNoAxeViolations(page);
});

test('a holder without a passkey who signs in through the issuer hands the account over after signing in there again', async ({
    page,
}, testInfo) => {
    test.setTimeout(120_000);
    const { link } = invite(testInfo);
    await authenticator(page, { transport: 'internal' });
    await page.goto(link);
    await page.getByRole('button', { name: 'Passkey aanmaken' }).click();
    await page.getByRole('button', { name: 'Downloaden' }).click();
    await clickThrough(page.getByRole('button', { name: 'Verder naar OpenCash' }));
    await expect(page.getByRole('heading', { level: 1, name: 'Overzicht' })).toBeVisible();

    await asIssuerUser(page, false);
    await page.goto('/account/passkeys');
    await page.getByRole('button', { name: 'Overdragen' }).click();
    const dialog = page.getByRole('dialog', { name: 'Account overdragen' });
    await expect(dialog).toContainText('Log eerst opnieuw in via je vereniging.');
    await expect(dialog.getByRole('textbox')).toHaveCount(0);
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'overdragen-eerst-uitgever');

    // Back from the issuer, the handover dialog asks the new person's name at once, and the passkey
    // dialog stays closed.
    await page.unrouteAll();
    await asIssuerUser(page, true, true);
    await page.goto('/account/passkeys');
    const back = page.getByRole('dialog', { name: 'Account overdragen' });
    await expect(back.getByRole('textbox', { name: 'Naam van de nieuwe persoon' })).toBeVisible();
    await expect(page.getByRole('dialog')).toHaveCount(1);
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'overdragen-na-uitgever');
});
