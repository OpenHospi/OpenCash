// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from './test';

import { expectNoAxeViolations } from './axe';

test('admin sign-in is off on a server without the Google Workspace settings', async ({ page }) => {
    await page.goto('/admin/sign-in');
    await expect(page.getByRole('heading', { level: 1, name: 'Inloggen bij OpenCash-beheer' })).toBeVisible();
    await expect(page.getByText('Inloggen bij het beheer staat uit op deze server.')).toBeVisible();
    await expect(page.getByRole('link', { name: 'Inloggen met Google' })).toHaveCount(0);
    await expectNoAxeViolations(page);
});

test('the bestuur suspends only with a reason and is told to leave out personal data', async ({ page }) => {
    await page.goto('/_fixtures/beheer/vereniging');
    await page.getByRole('button', { name: 'Schorsen' }).click();
    const dialog = page.getByRole('dialog', { name: 'Studentenvereniging Voorbeeld schorsen?' });
    await expect(dialog).toBeVisible();
    await expect(dialog.getByText('Zet geen persoonsgegevens in de reden.')).toBeVisible();
    const reason = dialog.getByRole('textbox', { name: 'Reden' });
    await expect(reason).toHaveAttribute('required', '');
    await expect(reason).toHaveAttribute('maxlength', '500');
    await dialog.getByRole('button', { name: 'Schorsen' }).click();
    await expect(dialog).toBeVisible();
    await expectNoAxeViolations(page);
});

test('a rejected vereniging gets no suspension', async ({ page }) => {
    await page.goto('/_fixtures/beheer/vereniging?state=rejected');
    await expect(page.getByRole('heading', { level: 1, name: 'Studentenvereniging Voorbeeld' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Schorsen' })).toHaveCount(0);
});

test('the bestuur writes a notice to one vereniging with a subject and a message', async ({ page }) => {
    await page.goto('/_fixtures/beheer/vereniging');
    await page.getByRole('button', { name: 'Bericht sturen' }).click();
    const dialog = page.getByRole('dialog', { name: 'Bericht aan Studentenvereniging Voorbeeld' });
    await expect(dialog).toBeVisible();
    const subject = dialog.getByRole('textbox', { name: 'Onderwerp' });
    const body = dialog.getByRole('textbox', { name: 'Bericht' });
    await expect(subject).toHaveAttribute('required', '');
    await expect(subject).toHaveAttribute('maxlength', '150');
    await expect(body).toHaveAttribute('required', '');
    await expect(body).toHaveAttribute('maxlength', '5000');
    await dialog.getByRole('button', { name: 'Versturen' }).click();
    await expect(dialog).toBeVisible();
    await expectNoAxeViolations(page);
});

test('the bestuur writes a notice to every vereniging from the list', async ({ page }) => {
    await page.goto('/_fixtures/beheer');
    await page.getByRole('button', { name: 'Bericht aan alle verenigingen' }).click();
    const dialog = page.getByRole('dialog', { name: 'Bericht aan alle verenigingen' });
    await expect(dialog).toBeVisible();
    await expect(
        dialog.getByText('Het bestuur en het algemene e-mailadres van de vereniging krijgen het per e-mail.'),
    ).toBeVisible();
    await expectNoAxeViolations(page);
});

test('the team searches the verenigingen, filters them by status and pages through them', async ({ page }) => {
    await page.goto('/_fixtures/beheer');
    await expect(page.getByText('64 verenigingen')).toBeVisible();
    await expect(page.getByRole('row').nth(1)).toContainText('Debatvereniging Voorbeeld 4');
    await expect(page.getByRole('row').nth(2)).toContainText('Debatvereniging Voorbeeld 12');
    await page.getByRole('button', { name: /^Status/ }).click();
    await page.getByRole('option', { name: /Geschorst/ }).click();
    await expect(page).toHaveURL(/status%5B%5D=suspended/);
    await page.keyboard.press('Escape');
    await expect(page.getByText('5 verenigingen')).toBeVisible();
    await page.getByRole('searchbox', { name: 'Zoek op naam' }).fill('Roei');
    await expect(page).toHaveURL(/zoek=Roei/);
    await expect(page.getByRole('row')).toHaveCount(2);
    await expectNoAxeViolations(page);
});

test('support reads the metadata and gets no decisions of the bestuur', async ({ page }) => {
    await page.goto('/_fixtures/beheer/vereniging?role=support');
    await expect(page.getByRole('heading', { level: 1, name: 'Studentenvereniging Voorbeeld' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Schorsen' })).toHaveCount(0);
    await expect(page.getByRole('button', { name: 'Bericht sturen' })).toHaveCount(0);
    await page.goto('/_fixtures/beheer?role=support');
    await expect(page.getByRole('heading', { level: 1, name: 'Verenigingen' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Bericht aan alle verenigingen' })).toHaveCount(0);
});

test('the bestuur lifts a suspension only with a reason', async ({ page }) => {
    await page.goto('/_fixtures/beheer/vereniging?state=suspended');
    await expect(page.getByRole('button', { name: 'Schorsen' })).toHaveCount(0);
    await page.getByRole('button', { name: 'Schorsing opheffen' }).click();
    const dialog = page.getByRole('dialog', { name: 'Schorsing van Studentenvereniging Voorbeeld opheffen?' });
    await expect(dialog).toBeVisible();
    const reason = dialog.getByRole('textbox', { name: 'Reden' });
    await expect(reason).toHaveAttribute('required', '');
    await expect(reason).toHaveAttribute('maxlength', '500');
    await dialog.getByRole('button', { name: 'Schorsing opheffen' }).click();
    // The browser keeps the dialog open on the empty reason; nothing leaves the page.
    await expect(dialog).toBeVisible();
    await expectNoAxeViolations(page);
});

test('support gets no lift of a suspension', async ({ page }) => {
    await page.goto('/_fixtures/beheer/vereniging?role=support&state=suspended');
    await expect(page.getByRole('heading', { level: 1, name: 'Studentenvereniging Voorbeeld' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Schorsing opheffen' })).toHaveCount(0);
});

test('the bestuur records a preservation order and lifts it', async ({ page }) => {
    await page.goto('/_fixtures/beheer/vereniging');
    await page.getByRole('button', { name: 'Bewaarbevel vastleggen' }).click();
    const dialog = page.getByRole('dialog', { name: 'Bewaarbevel voor Studentenvereniging Voorbeeld vastleggen?' });
    await expect(dialog).toBeVisible();
    await expect(
        dialog.getByText('Zolang het loopt, verwijdert het bewaarschema niets van deze vereniging.'),
    ).toBeVisible();
    await expectNoAxeViolations(page);
    await dialog.getByRole('button', { name: 'Annuleren' }).click();
    await expect(dialog).toBeHidden();

    await page.goto('/_fixtures/beheer/vereniging?state=held');
    await expect(page.getByText('Er loopt een bewaarbevel.')).toBeVisible();
    await expect(page.getByRole('button', { name: 'Bewaarbevel opheffen' })).toBeVisible();
    await expectNoAxeViolations(page);
});

test('support records no preservation order', async ({ page }) => {
    await page.goto('/_fixtures/beheer/vereniging?role=support');
    await expect(page.getByRole('heading', { level: 1, name: 'Studentenvereniging Voorbeeld' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Bewaarbevel vastleggen' })).toHaveCount(0);
});

test('the bestuur records a bezwaar against a rejection with the day it came in', async ({ page }) => {
    await page.goto('/_fixtures/beheer/vereniging?state=rejected');
    await expect(page.getByRole('button', { name: 'Bezwaar gegrond' })).toHaveCount(0);
    await page.getByRole('button', { name: 'Bezwaar vastleggen' }).click();
    const dialog = page.getByRole('dialog', { name: 'Bezwaar van Studentenvereniging Voorbeeld vastleggen?' });
    await expect(dialog).toBeVisible();
    await expect(
        dialog.getByText('Zolang het bezwaar loopt, verwijdert OpenCash niets van deze vereniging.'),
    ).toBeVisible();
    const received = dialog.getByLabel('Ontvangen op');
    await expect(received).toHaveAttribute('type', 'date');
    await expect(received).toHaveAttribute('required', '');
    await dialog.getByRole('button', { name: 'Bezwaar vastleggen' }).click();
    // The browser keeps the dialog open without a day; nothing leaves the page.
    await expect(dialog).toBeVisible();
    await expectNoAxeViolations(page);
});

test('the bestuur upholds or dismisses a running bezwaar', async ({ page }) => {
    await page.goto('/_fixtures/beheer/vereniging?state=bezwaar');
    await expect(page.getByText('Er loopt een bezwaar, ontvangen op 17 dec 2026.')).toBeVisible();
    await expect(page.getByRole('button', { name: 'Bezwaar vastleggen' })).toHaveCount(0);
    await expectNoAxeViolations(page);
    await page.getByRole('button', { name: 'Bezwaar gegrond' }).click();
    const uphold = page.getByRole('dialog', { name: 'Bezwaar van Studentenvereniging Voorbeeld gegrond verklaren?' });
    await expect(
        uphold.getByText('De vereniging wordt actief en het bestuur krijgt de goedkeuring per e-mail.'),
    ).toBeVisible();
    await expectNoAxeViolations(page);
    await uphold.getByRole('button', { name: 'Annuleren' }).click();
    await expect(uphold).toBeHidden();
    await page.getByRole('button', { name: 'Bezwaar ongegrond' }).click();
    const dismiss = page.getByRole('dialog', {
        name: 'Bezwaar van Studentenvereniging Voorbeeld ongegrond verklaren?',
    });
    await expect(
        dismiss.getByText('De 30 dagen voor de export tellen vanaf vandaag. Daarna verwijdert OpenCash alles.'),
    ).toBeVisible();
});

test('support reads a running bezwaar and decides nothing', async ({ page }) => {
    await page.goto('/_fixtures/beheer/vereniging?role=support&state=bezwaar');
    await expect(page.getByText('Er loopt een bezwaar, ontvangen op 17 dec 2026.')).toBeVisible();
    await expect(page.getByRole('button', { name: 'Bezwaar gegrond' })).toHaveCount(0);
    await expect(page.getByRole('button', { name: 'Bezwaar ongegrond' })).toHaveCount(0);
    await expectNoAxeViolations(page);
});

const shellPages = [
    { path: '/_fixtures/beheer', h1: 'Verenigingen', current: 'Verenigingen' },
    { path: '/_fixtures/beheer?state=empty', h1: 'Verenigingen', current: 'Verenigingen' },
    { path: '/_fixtures/beheer/aanmeldingen', h1: 'Aanmeldingen', current: 'Aanmeldingen' },
    { path: '/_fixtures/beheer/aanmeldingen?state=empty', h1: 'Aanmeldingen', current: 'Aanmeldingen' },
    { path: '/_fixtures/beheer/vereniging', h1: 'Studentenvereniging Voorbeeld', current: 'Verenigingen' },
    { path: '/_fixtures/beheer/vereniging?state=pending', h1: 'Dispuut Voorbeeld', current: 'Aanmeldingen' },
];

for (const { path, h1, current } of shellPages) {
    test(`${path} stands in the admin shell on a desktop`, async ({ page }) => {
        await page.goto(path);
        await expect(page.getByRole('heading', { level: 1, name: h1 })).toBeVisible();
        const nav = page.getByRole('navigation', { name: 'Hoofdmenu' });
        await expect(nav.getByRole('link', { name: 'Verenigingen' })).toBeVisible();
        await expect(nav.getByRole('link', { name: 'Aanmeldingen' })).toBeVisible();
        await expect(nav.getByRole('link', { name: current })).toHaveAttribute('aria-current', 'page');
        await expect(page.getByText('Alleen metadata', { exact: true })).toBeVisible();
        await expectNoAxeViolations(page);
    });

    test(`${path} opens its menu on a phone`, async ({ page }) => {
        await page.setViewportSize({ width: 390, height: 844 });
        await page.goto(path);
        await expect(page.getByRole('heading', { level: 1, name: h1 })).toBeVisible();
        await expectNoAxeViolations(page);
        await page.getByRole('button', { name: 'Menu in- of uitklappen' }).click();
        const menu = page.getByRole('dialog');
        // The sheet's slide-in starts once Base UI drops its starting style; axe then waits it out.
        await expect(menu).not.toHaveAttribute('data-starting-style');
        await expect(menu.getByRole('link', { name: current })).toHaveAttribute('aria-current', 'page');
        await expect(menu.getByText('beheer@example.test')).toBeVisible();
        await expectNoAxeViolations(page);
    });
}

test('the metadata badge tells in full what the dashboard reads', async ({ page }) => {
    await page.goto('/_fixtures/beheer');
    const badge = page.getByText('Alleen metadata', { exact: true });
    await expect(badge).toHaveAccessibleDescription('Alleen metadata. Geen boekhouding, geen documenten.');
    // The badge follows the sidebar's toggle in the top bar and opens its tooltip on keyboard focus.
    await page.getByRole('main').getByRole('button', { name: 'Menu in- of uitklappen' }).focus();
    await page.keyboard.press('Tab');
    await expect(badge).toBeFocused();
    await expect(page.locator('[data-slot=tooltip-content]')).toHaveText(
        'Alleen metadata. Geen boekhouding, geen documenten.',
    );
    await expectNoAxeViolations(page);
});

test('the Aanmeldingen item counts the signups waiting, for support and the bestuur', async ({ page }) => {
    for (const role of ['support', 'bestuur']) {
        await page.goto(`/_fixtures/beheer?role=${role}`);
        const entry = page
            .getByRole('navigation', { name: 'Hoofdmenu' })
            .locator('[data-sidebar=menu-item]')
            .filter({ has: page.getByRole('link', { name: /^Aanmeldingen/ }) });
        await expect(entry.getByRole('link')).toHaveAccessibleName('Aanmeldingen, 2 open');
        await expect(entry.locator('[data-sidebar=menu-badge]')).toHaveText('2');
        await expectNoAxeViolations(page);
    }
});

test('no count shows when no signup waits', async ({ page }) => {
    await page.goto('/_fixtures/beheer/aanmeldingen?state=empty');
    const nav = page.getByRole('navigation', { name: 'Hoofdmenu' });
    const entry = nav
        .locator('[data-sidebar=menu-item]')
        .filter({ has: page.getByRole('link', { name: 'Aanmeldingen', exact: true }) });
    await expect(entry).toBeVisible();
    await expect(entry.locator('[data-sidebar=menu-badge]')).toHaveCount(0);
});

test('the admin menu names the admin and role and signs out', async ({ page }) => {
    await page.goto('/_fixtures/beheer?role=support');
    await page.getByRole('button', { name: /beheer@example\.test/ }).click();
    const menu = page.getByRole('menu');
    await expect(menu.getByText('Support', { exact: true })).toBeVisible();
    await expect(menu.getByRole('menuitem', { name: 'Uitloggen', exact: true })).toBeVisible();
    await expect(menu.getByRole('menuitem', { name: 'Overal uitloggen' })).toHaveCount(0);
    await expectNoAxeViolations(page);
});

test('an empty list says so', async ({ page }) => {
    await page.goto('/_fixtures/beheer?state=empty');
    await expect(page.getByText('Nog geen verenigingen.')).toBeVisible();
    await page.goto('/_fixtures/beheer/aanmeldingen?state=empty');
    await expect(page.getByText('Geen aanmeldingen in afwachting.')).toBeVisible();
});

test('the vereniging page shows its metadata and its signup as cards', async ({ page }) => {
    await page.goto('/_fixtures/beheer/vereniging?state=pending');
    await expect(page.getByRole('heading', { level: 2, name: 'Gegevens' })).toBeVisible();
    await expect(page.getByRole('heading', { level: 2, name: 'Aanmelding' })).toBeVisible();
    await expect(page.getByRole('link', { name: 'Aanmeldingen' }).first()).toBeVisible();
    await expect(page.getByRole('heading', { level: 2, name: 'Aanvrager' })).toBeVisible();
    await expect(page.getByText('Sam Voorbeeld', { exact: true })).toBeVisible();
    await expect(page.getByRole('link', { name: 'voorzitter@example.org' })).toHaveAttribute(
        'href',
        'mailto:voorzitter@example.org',
    );
    await expect(page.getByRole('link', { name: 'bestuur@example.org' })).toHaveAttribute(
        'href',
        'mailto:bestuur@example.org',
    );
    await expectNoAxeViolations(page);
});

test('support approves, asks or rejects a pending signup, and reads the answer', async ({ page }) => {
    await page.goto('/_fixtures/beheer/vereniging?state=pending&role=support');
    await expect(page.getByRole('heading', { level: 2, name: 'Vragen' })).toBeVisible();
    await expect(page.getByText('De statuten staan op https://dispuut.example.org/statuten.')).toBeVisible();
    await expect(page.getByRole('button', { name: 'Goedkeuren' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Vraag stellen' })).toBeVisible();

    await page.getByRole('button', { name: 'Afwijzen' }).click();
    const dialog = page.getByRole('dialog', { name: 'Dispuut Voorbeeld afwijzen?' });
    await expect(dialog.getByRole('radio')).toHaveCount(5);
    await expect(dialog.getByRole('button', { name: 'Afwijzen' })).toBeDisabled();
    await dialog.getByRole('radio', { name: 'Geen antwoord op onze vraag binnen 14 dagen' }).check();
    await expect(dialog.getByRole('textbox', { name: 'Toelichting (optioneel)' })).toBeVisible();
    await expect(dialog.getByRole('button', { name: 'Afwijzen' })).toBeEnabled();
    await expectNoAxeViolations(page);
    await page.keyboard.press('Escape');

    await page.getByRole('button', { name: 'Vraag stellen' }).click();
    const ask = page.getByRole('dialog', { name: 'Vraag aan Dispuut Voorbeeld' });
    await expect(ask.getByRole('textbox', { name: 'Vraag' })).toBeVisible();
    await expectNoAxeViolations(page);
});

test('an active vereniging offers no review decisions', async ({ page }) => {
    await page.goto('/_fixtures/beheer/vereniging');
    await expect(page.getByRole('heading', { level: 1, name: 'Studentenvereniging Voorbeeld' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Goedkeuren' })).toHaveCount(0);
    await expect(page.getByRole('button', { name: 'Afwijzen' })).toHaveCount(0);
});

test('the queue marks a signup whose question is answered', async ({ page }) => {
    await page.goto('/_fixtures/beheer/aanmeldingen');
    const row = page.getByRole('row').filter({ hasText: 'Dispuut Voorbeeld' });
    await expect(row.getByText('Beantwoord', { exact: true })).toBeVisible();
});

test('the team sorts the storage per vereniging and boekjaar and sees the mark far above the median', async ({
    page,
}) => {
    await page.goto('/_fixtures/beheer/opslag');
    await expect(page.getByRole('heading', { level: 1, name: 'Opslag' })).toBeVisible();
    await expect(page.getByText('Mediaan per boekjaar: 142,6 MB')).toBeVisible();
    const rows = page.getByRole('row');
    await expect(rows.nth(1)).toContainText('Meer dan 5× de mediaan');
    await expect(rows.nth(1)).toContainText('2.480 MB');
    await expect(page.getByRole('cell', { name: 'Buiten een boekjaar' })).toBeVisible();
    const size = page.getByRole('columnheader', { name: 'Sorteren op grootte' });
    await expect(size).toHaveAttribute('aria-sort', 'descending');
    await page.getByRole('button', { name: 'Sorteren op grootte' }).click();
    await page.getByRole('menuitem', { name: 'Oplopend' }).click();
    await expect(page).toHaveURL(/\?dir=asc$/);
    await expect(size).toHaveAttribute('aria-sort', 'ascending');
    await expect(rows.nth(1)).toContainText('0,9 MB');
    await expectNoAxeViolations(page);
});
