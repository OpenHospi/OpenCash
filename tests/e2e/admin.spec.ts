// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';

test('admin sign-in is off on a server without the Google Workspace settings', async ({ page }) => {
    await page.goto('/admin/sign-in');
    await expect(page.getByRole('heading', { level: 1, name: 'Inloggen bij OpenCash-beheer' })).toBeVisible();
    await expect(page.getByText('Inloggen bij het beheer staat uit op deze server.')).toBeVisible();
    await expect(page.getByRole('link', { name: 'Inloggen met Google' })).toHaveCount(0);
    await expectNoAxeViolations(page);
});

test('the bestuur starts a deletion only after it ticks that no preservation order runs', async ({ page }) => {
    await page.goto('/_fixtures/beheer/vereniging');
    await page.getByRole('button', { name: 'Verwijderen starten' }).click();
    const dialog = page.getByRole('dialog', { name: 'Verwijderen van Studentenvereniging Voorbeeld starten?' });
    await expect(dialog).toBeVisible();
    await expectNoAxeViolations(page);
    const start = dialog.getByRole('button', { name: 'Verwijderen starten' });
    await expect(start).toBeDisabled();
    await dialog.getByRole('checkbox').check();
    await expect(start).toBeEnabled();
    await dialog.getByRole('button', { name: 'Annuleren' }).click();
    await expect(dialog).toBeHidden();
});

test('the deletion dialog stays open and shows the error the server returns', async ({ page }) => {
    await page.goto('/_fixtures/beheer/vereniging');
    // The journey has no admin session, so the server's refusal is played back as Inertia sends it.
    await page.route('**/admin/verenigingen/1/deletion', async (route) => {
        const response = await route.fetch({ url: '/_fixtures/beheer/vereniging', method: 'GET' });
        const body = await response.json();
        body.props.errors = { no_preservation_order: 'preservationOrder' };
        await route.fulfill({ response, json: body });
    });
    await page.getByRole('button', { name: 'Verwijderen starten' }).click();
    const dialog = page.getByRole('dialog', { name: 'Verwijderen van Studentenvereniging Voorbeeld starten?' });
    await dialog.getByRole('checkbox').check();
    await dialog.getByRole('button', { name: 'Verwijderen starten' }).click();
    await expect(dialog).toBeVisible();
    await expect(dialog.getByText('Bevestig dat er geen bewaarbevel loopt.')).toBeVisible();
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
    await expect(page.getByRole('button', { name: 'Verwijderen starten' })).toBeVisible();
});

test('a vereniging that is not leaving offers no deletion', async ({ page }) => {
    await page.goto('/_fixtures/beheer/vereniging?state=staying');
    await expect(page.getByRole('button', { name: 'Schorsen' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Verwijderen starten' })).toHaveCount(0);
});

test('support reads the metadata and gets no decisions of the bestuur', async ({ page }) => {
    await page.goto('/_fixtures/beheer/vereniging?role=support');
    await expect(page.getByRole('heading', { level: 1, name: 'Studentenvereniging Voorbeeld' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Schorsen' })).toHaveCount(0);
    await expect(page.getByRole('button', { name: 'Verwijderen starten' })).toHaveCount(0);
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

test('the bestuur records a preservation order, which hides the deletion until it is lifted', async ({ page }) => {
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
    await expect(page.getByRole('button', { name: 'Verwijderen starten' })).toHaveCount(0);
    await expect(page.getByRole('button', { name: 'Bewaarbevel opheffen' })).toBeVisible();
    await expectNoAxeViolations(page);
});

test('support records no preservation order', async ({ page }) => {
    await page.goto('/_fixtures/beheer/vereniging?role=support');
    await expect(page.getByRole('heading', { level: 1, name: 'Studentenvereniging Voorbeeld' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Bewaarbevel vastleggen' })).toHaveCount(0);
});
