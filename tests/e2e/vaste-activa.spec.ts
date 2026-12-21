// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { expectPopoverClosed } from './popover';
import { euroCents, euroInput } from './money';
import { clickThrough, screenshot, signInAsPenningmeester } from './session';

test('the penningmeester makes an asset of the beginbalans and sees its depreciation', async ({ page }, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);

    await page.getByRole('link', { name: 'Boekingen' }).click();
    await page.getByRole('link', { name: 'Beginbalans', exact: true }).click();
    await page.getByRole('textbox', { name: /Beginsaldo 0100 / }).fill('1.500');
    await page.getByRole('textbox', { name: /Beginsaldo 0500 / }).fill('1.500');
    await clickThrough(page.getByRole('button', { name: 'Boeken' }));
    await expect(page.getByText('0 activa')).toBeVisible();

    await page.getByRole('button', { name: /^Activum maken van / }).click();
    const dialog = page.getByRole('dialog');
    await dialog.getByRole('textbox', { name: 'Naam' }).fill('Tapinstallatie');
    // Taken into use two years before the beginbalans: back two years in the calendar.
    const aanschaf = dialog.getByRole('button', { name: 'Aanschaf', exact: true });
    await aanschaf.click();
    for (let month = 0; month < 24; month++) {
        await page.locator('.rdp-button_previous').click();
    }
    await page.locator('[data-day$="-15"] button').click();
    // The calendar hands focus back to its button as it closes; typing on before that loses the
    // kostenplaats the combobox holds.
    await expectPopoverClosed(page, aanschaf);
    await dialog.getByRole('textbox', { name: 'Aanschafprijs' }).fill('1.500');
    await dialog.getByRole('combobox', { name: 'Kostenplaats' }).fill('100');
    await page.getByRole('option', { name: /^100 Algemeen/ }).click();
    await dialog.getByRole('spinbutton', { name: 'Levensduur in jaren' }).fill('5');
    await expectNoAxeViolations(page);
    await clickThrough(dialog.getByRole('button', { name: 'Activum maken' }));
    await expect(page.getByText('1 activum')).toBeVisible();

    await clickThrough(page.getByRole('link', { name: 'Vaste activa' }).first());
    await expect(page.getByRole('heading', { level: 1, name: 'Vaste activa' })).toBeVisible();
    await expect(page.getByRole('rowheader', { name: 'Tapinstallatie Roerende zaak' })).toBeVisible();
    await expect(page.getByText('Sluit aan op de balans')).toBeVisible();
    await expect(page.getByRole('button', { name: 'Afschrijving boeken' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'vaste-activa');

    // Afgeschreven and Boekwaarde open the account each comes from, in the boekjaar shown.
    const boekjaar =
        (await page
            .locator('header')
            .getByRole('button', { name: /^Boekjaar \d{4}-\d{4}$/ })
            .getAttribute('aria-label')) ?? '';
    for (const number of ['0110', '0100']) {
        await clickThrough(page.getByRole('link', { name: new RegExp(`Rekening ${number} openen$`) }));
        await expect(page.getByRole('heading', { level: 1, name: new RegExp(`^${number} `) })).toBeVisible();
        await expect(page.locator('header').getByRole('button', { name: boekjaar })).toBeVisible();
        await page.goBack();
        await expect(page.getByRole('heading', { level: 1, name: 'Vaste activa' })).toBeVisible();
    }

    await clickThrough(page.getByRole('button', { name: 'Afschrijving boeken' }));
    await expect(page.getByText(/^Geboekt als \d{4}-0002\.$/)).toBeVisible();
    await expectNoAxeViolations(page);

    // The server computes the difference of a disposal before it is booked: without proceeds the
    // book value is lost, and proceeds of the book value plus € 100,00 are a gain of € 100,00. The
    // book value depends on today's date, so the gain is checked against the loss.
    await page.getByRole('button', { name: 'Acties voor Tapinstallatie' }).click();
    await page.getByRole('menuitem', { name: 'Afvoeren of verkopen' }).click();
    const disposal = page.getByRole('dialog', { name: /^Tapinstallatie afvoeren/ });
    await disposal.getByRole('button', { name: 'Datum', exact: true }).click();
    await page.locator('[data-today] button').click();
    await clickThrough(disposal.getByRole('button', { name: 'Verschil berekenen' }));
    await expect(disposal.getByRole('status')).toHaveText(/^Boekverlies €\s[\d.]+,\d{2}$/);
    const loss = euroCents((await disposal.getByRole('status').textContent()) ?? '');
    expect(loss).toBeGreaterThan(0);
    expect(loss).toBeLessThanOrEqual(150_000);
    await disposal.getByLabel('Opbrengst').fill(euroInput(loss + 10_000));
    await clickThrough(disposal.getByRole('button', { name: 'Verschil berekenen' }));
    await expect(disposal.getByRole('status')).toHaveText('Boekwinst € 100,00');
    await expectNoAxeViolations(page);
});
