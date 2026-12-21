// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { type Browser, type Page, type TestInfo, expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { authenticator, clickThrough, screenshot, seedCast, signInAsPenningmeester } from './session';

test('the penningmeester records a payment to a member, sees the warning at the monthly limit and removes it', async ({
    page,
}, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);

    await page.goto('/betalingen-aan-personen?jaar=2026');
    const overview = page.getByRole('tabpanel', { name: 'Jaaroverzicht' });
    await expect(overview.getByText('Nog geen betalingen in dit jaar.')).toBeVisible();
    await expect(page.getByText('Maandgrens € 220,00')).toBeVisible();
    await expectNoAxeViolations(page);

    await page.getByRole('button', { name: 'Betaling vastleggen' }).click();
    const dialog = page.getByRole('dialog');
    await dialog.getByRole('combobox', { name: 'Lid' }).click();
    await page.getByRole('option', { name: 'Sam Proef' }).click();
    await dialog.getByLabel('Datum').fill('2026-10-01');
    await dialog.getByRole('textbox', { name: 'Bedrag' }).fill('250');
    await dialog.getByLabel('Eerste maand').fill('2026-09');
    // Hours are read as Dutch writes them; text that holds no number is refused at the field.
    const hours = dialog.getByRole('textbox', { name: 'Uren' });
    await hours.fill('twaalf');
    await dialog.getByRole('button', { name: 'Opslaan' }).click();
    await expect(dialog.getByText('Vul een aantal uren van meer dan 0 in.')).toBeVisible();
    await expect(hours).toHaveAttribute('aria-invalid', 'true');
    await expectNoAxeViolations(page);
    await hours.fill('1.000,5');
    const saved = page.waitForRequest((request) => request.method() === 'POST');
    await dialog.getByRole('button', { name: 'Opslaan' }).click();
    expect((await saved).postDataJSON()).toMatchObject({ minutes: 60030 });
    await expect(dialog).toBeHidden();

    // The server counts the month and names the limit; the page shows its verdict.
    const person = overview.getByRole('row', { name: /Sam Proef/ });
    await expect(person).toContainText('€ 250,00');
    await expect(person).toContainText('Boven de maandgrens');
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'betalingen-aan-personen');

    await page.getByRole('tab', { name: 'Register' }).click();
    const register = page.getByRole('tabpanel', { name: 'Register' });
    await expect(register.getByRole('row', { name: /Sam Proef/ })).toContainText('€ 250,00');
    await expectNoAxeViolations(page);

    await page.getByRole('tab', { name: 'Jaaroverzicht' }).click();
    await clickThrough(person.getByRole('link', { name: 'Sam Proef' }));
    await expect(page.getByRole('heading', { level: 1, name: 'Sam Proef' })).toBeVisible();
    await expect(page.getByText('Boven de maandgrens in september.')).toBeVisible();
    await expect(page.getByRole('button', { name: /^Boven een grens kan de hele vergoeding loon zijn/ })).toBeVisible();
    await expect(page.getByRole('row', { name: /september/ })).toContainText('€ 250,00');
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'betalingen-aan-personen-persoon');

    await page.goto('/betalingen-aan-personen?jaar=2026');
    await page.getByRole('tab', { name: 'Register' }).click();
    await register.getByRole('button', { name: 'Acties voor Sam Proef' }).click();
    await page.getByRole('menuitem', { name: 'Betaling verwijderen' }).click();
    await clickThrough(page.getByRole('dialog').getByRole('button', { name: 'Betaling verwijderen' }));
    await expect(register.getByText('Nog geen betalingen in dit jaar.')).toBeVisible();
});

/** Enrols the seeded user behind `link` in a browser of their own. */
async function enrol(browser: Browser, testInfo: TestInfo, link: string): Promise<Page> {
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
    return page;
}

test('a bestuurslid who may book reads the register and gets no write action', async ({ browser }, testInfo) => {
    test.setTimeout(180_000);
    const { invitations } = seedCast();
    const link = (role: string) => invitations.find((invitation) => invitation.role === role)?.link ?? '';

    const pen = await enrol(browser, testInfo, link('penningmeester'));
    // Bo holds her role once she accepted the invitation.
    const bo = await enrol(browser, testInfo, link('bestuur'));
    await pen.goto('/betalingen-aan-personen?jaar=2026');
    await pen.getByRole('button', { name: 'Betaling vastleggen' }).click();
    const dialog = pen.getByRole('dialog');
    await dialog.getByRole('combobox', { name: 'Lid' }).click();
    await pen.getByRole('option', { name: 'Lou Lid' }).click();
    await dialog.getByLabel('Datum').fill('2026-10-01');
    await dialog.getByRole('textbox', { name: 'Bedrag' }).fill('50');
    await dialog.getByLabel('Eerste maand').fill('2026-09');
    await clickThrough(dialog.getByRole('button', { name: 'Opslaan' }));
    await expect(dialog).toBeHidden();
    await pen.goto('/settings/users');
    const mayBook = pen.getByRole('switch', { name: 'Bo Bestuur mag boeken' });
    await clickThrough(mayBook);
    await expect(mayBook).toBeChecked();

    await bo.goto('/betalingen-aan-personen?jaar=2026');
    const person = bo.getByRole('tabpanel', { name: 'Jaaroverzicht' }).getByRole('row', { name: /Lou Lid/ });
    await expect(person).toContainText('€ 50,00');
    await expect(bo.getByRole('button', { name: 'Betaling vastleggen' })).toHaveCount(0);
    await expect(bo.getByRole('button', { name: 'Regeling 2026' })).toHaveCount(0);
    await expect(bo.getByText(/^Regeling 2026:/)).toBeVisible();
    await expectNoAxeViolations(bo);
    await screenshot(bo, testInfo, 'betalingen-aan-personen-alleen-lezen');

    await bo.getByRole('tab', { name: 'Register' }).click();
    const register = bo.getByRole('tabpanel', { name: 'Register' });
    await expect(register.getByRole('row', { name: /Lou Lid/ })).toContainText('€ 50,00');
    await expect(register.getByRole('button', { name: /^Acties voor/ })).toHaveCount(0);
    await expectNoAxeViolations(bo);

    await bo.getByRole('tab', { name: 'Jaaroverzicht' }).click();
    await clickThrough(person.getByRole('link', { name: 'Lou Lid' }));
    await expect(bo.getByRole('heading', { level: 1, name: 'Lou Lid' })).toBeVisible();
    await expect(bo.getByRole('checkbox', { name: '21 of ouder in 2026' })).toBeDisabled();
    await expectNoAxeViolations(bo);
});
