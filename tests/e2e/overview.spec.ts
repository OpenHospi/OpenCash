// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from './test';

import { expectNoAxeViolations } from './axe';
import { invoice } from './pdf';
import { answered, authenticator, clickThrough, screenshot, seedCast, signInAsPenningmeester } from './session';

test.use({ viewport: { width: 1440, height: 900 } });

test('the overview shows the figures, the commissies and the last entries the server computed', async ({
    page,
}, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);
    await expect(page.getByText('Nog geen boekingen')).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'overzicht-leeg');

    await page.getByRole('link', { name: 'Instellingen' }).click();
    await page.getByRole('navigation', { name: 'Onderdelen' }).getByRole('link', { name: 'Kostenplaatsen' }).click();
    await page.getByRole('button', { name: 'Acties voor Algemeen' }).click();
    await clickThrough(page.getByRole('menuitem', { name: 'Markeren als commissie' }));
    await expect(page.getByRole('rowheader', { name: 'Algemeen Commissie' })).toBeVisible();

    await page.getByRole('link', { name: 'Boekingen' }).click();
    await page.getByRole('link', { name: 'Nieuwe boeking' }).first().click();
    await page
        .getByRole('combobox', { name: /Categorie/ })
        .first()
        .fill('4010');
    await page.getByRole('option', { name: /4010/ }).click();
    await page
        .getByRole('textbox', { name: /Bedrag/ })
        .first()
        .fill('34,95');
    await page.getByLabel('Omschrijving').fill('Taart bestuurswissel');
    await clickThrough(page.getByRole('button', { name: 'Boeken' }));
    await expect(page.getByRole('cell', { name: /Taart bestuurswissel/ })).toBeVisible();

    await clickThrough(page.getByRole('link', { name: 'Overzicht', exact: true }));
    await expect(page.getByRole('heading', { level: 1, name: 'Overzicht' })).toBeVisible();
    await expect(page.locator('header').getByRole('button', { name: /^Boekjaar \d{4}-\d{4}$/ })).toBeVisible();
    await expect(page.getByRole('link', { name: 'Saldo bank en kas openen' })).toHaveAttribute(
        'href',
        /\/rapporten\/grootboek\?boekjaar=\d+$/,
    );
    await expect(page.getByRole('link', { name: 'Te ontvangen openen' })).toBeVisible();
    await expect(page.getByText('-€ 34,95').first()).toBeVisible();
    await expect(page.getByRole('heading', { level: 2, name: 'Commissies' })).toBeVisible();
    await expect(page.getByRole('cell', { name: 'Taart bestuurswissel' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'overzicht');

    // The card's one link stretches over it, so a click on the card's middle opens the kostenplaats.
    await clickThrough(
        page.locator('[data-slot="card"]', { has: page.getByRole('link', { name: 'Algemeen openen' }) }),
    );
    await expect(page.getByRole('heading', { level: 1, name: '100 Algemeen' })).toBeVisible();
});

test('each role reads the overview it may: the kascommissie its own view, and only whoever books gets an action', async ({
    browser,
}, testInfo) => {
    test.setTimeout(180_000);
    const { invitations } = seedCast();
    for (const { role, link } of invitations) {
        const context = await browser.newContext({
            colorScheme: testInfo.project.name === 'dark' ? 'dark' : 'light',
            viewport: { width: 1440, height: 900 },
        });
        const page = await context.newPage();
        await authenticator(page, { transport: 'internal' });
        await page.goto(link);
        await page.getByRole('button', { name: 'Passkey aanmaken' }).click();
        const downloading = page.waitForEvent('download');
        await page.getByRole('button', { name: 'Downloaden' }).click();
        await downloading;
        await clickThrough(page.getByRole('button', { name: 'Verder naar OpenCash' }));
        await expect(page.getByRole('heading', { level: 1, name: 'Overzicht' })).toBeVisible();

        if (role === 'lid') {
            await expect(page.getByText(/^Welkom, /)).toBeVisible();
            await expect(page.getByText('Nog geen boekingen')).toHaveCount(0);
        } else if (role === 'penningmeester') {
            await expect(page.getByText('Nog geen boekingen')).toBeVisible();
            await page.getByRole('link', { name: 'Nieuwe boeking' }).click();
            await page
                .getByRole('combobox', { name: /Categorie/ })
                .first()
                .fill('4010');
            await page.getByRole('option', { name: /4010/ }).click();
            await page
                .getByRole('textbox', { name: /Bedrag/ })
                .first()
                .fill('34,95');
            await page.getByLabel('Omschrijving').fill('Taart bestuurswissel');
            await clickThrough(page.getByRole('button', { name: 'Boeken' }));
            await expect(page.getByRole('cell', { name: /Taart bestuurswissel/ })).toBeVisible();
            await clickThrough(page.getByRole('link', { name: 'Overzicht', exact: true }));
            await expect(page.getByRole('link', { name: 'Te ontvangen openen' })).toBeVisible();
        } else if (role === 'kascommissie') {
            await expect(page.getByRole('heading', { level: 2, name: 'Saldibalans' })).toBeVisible();
            await expect(page.getByRole('rowheader', { name: /4010/ })).toBeVisible();
            await expect(page.getByRole('link', { name: 'Contributie openen' })).toBeVisible();
            await expect(page.getByRole('link', { name: 'Te ontvangen openen' })).toHaveCount(0);
            await expect(page.getByRole('link', { name: 'Nieuwe boeking' })).toHaveCount(0);
            await expect(page.getByRole('heading', { name: 'Te doen' })).toHaveCount(0);
        } else {
            await expect(page.getByRole('link', { name: 'Te ontvangen openen' })).toBeVisible();
            await expect(page.getByRole('cell', { name: 'Taart bestuurswissel' })).toBeVisible();
            await expect(page.getByRole('link', { name: 'Nieuwe boeking' })).toHaveCount(0);
        }
        await expectNoAxeViolations(page);
        await screenshot(page, testInfo, `overzicht-${role}`);
        await context.close();
    }
});

test('what is still open shows on the overview and in the handover dialog, each line a link', async ({
    page,
}, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);

    const draft = async (amount: string, keep: 'Boeken' | 'Bewaren als concept') => {
        await page.goto('/boekingen/nieuw');
        await page
            .getByRole('combobox', { name: /Categorie/ })
            .first()
            .fill('4010');
        await page.getByRole('option', { name: /4010/ }).click();
        await page
            .getByRole('textbox', { name: /Bedrag/ })
            .first()
            .fill(amount);
        await page.getByLabel('Omschrijving').fill('Taart bestuurswissel');
        await clickThrough(page.getByRole('button', { name: keep }));
    };
    await draft('34,95', 'Boeken');
    await expect(page.getByRole('cell', { name: /Taart bestuurswissel/ })).toBeVisible();
    await clickThrough(page.getByRole('link', { name: 'Overzicht', exact: true }));
    await expect(page.getByRole('heading', { level: 2, name: 'Te doen' })).toBeVisible();
    await expect(page.getByText('Er staat niets open.')).toBeVisible();

    await draft('12,50', 'Bewaren als concept');
    await clickThrough(page.getByRole('link', { name: 'Overzicht', exact: true }));
    const concept = page.getByRole('link', { name: '1 concept' });
    await expect(concept).toHaveAttribute('href', '/boekingen/concepten');
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'overzicht-open-werk');

    await page.goto('/account/passkeys');
    await page.getByRole('button', { name: 'Overdragen' }).click();
    const dialog = page.getByRole('dialog', { name: 'Account overdragen' });
    await expect(dialog.getByRole('heading', { name: 'Zo staat het ervoor' })).toBeVisible();
    await expect(dialog.getByRole('link', { name: '1 concept' })).toBeVisible();
    await expect(dialog.getByRole('button', { name: 'Overdragen' })).toBeEnabled();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'overdragen-open-werk');
    await clickThrough(dialog.getByRole('link', { name: '1 concept' }));
    await expect(page.getByRole('heading', { level: 1, name: 'Concepten' })).toBeVisible();
});

test('a boekjaar without entries still shows what is open, and the documents line opens the documents to link', async ({
    page,
}, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);

    await page.goto('/documenten');
    await page.getByRole('button', { name: 'Uploaden' }).click();
    await page
        .getByLabel('Bestanden')
        .setInputFiles({ name: 'factuur-zaalhuur.pdf', mimeType: 'application/pdf', buffer: invoice() });
    const uploaded = answered(page, '/documenten');
    await page.getByRole('dialog').getByRole('button', { name: 'Uploaden' }).click();
    await uploaded;

    await clickThrough(page.getByRole('link', { name: 'Overzicht', exact: true }));
    await expect(page.getByText('Nog geen boekingen')).toBeVisible();
    await expect(page.getByRole('heading', { level: 2, name: 'Te doen' })).toBeVisible();
    const documents = page.getByRole('link', { name: '1 document te koppelen' });
    await expect(documents).toHaveAttribute('href', '/documenten');
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'overzicht-leeg-open-werk');

    await clickThrough(documents);
    await expect(page.getByRole('heading', { level: 1, name: 'Documenten' })).toBeVisible();
    await expect(page.getByRole('tab', { name: /Nog te koppelen/ })).toHaveAttribute('aria-selected', 'true');
    await expect(page.getByRole('button', { name: 'factuur-zaalhuur.pdf', exact: true })).toBeVisible();
});
