// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { authenticator, clickThrough, invite, screenshot, signInAsPenningmeester } from './session';

test('the penningmeester records the btw status and turns on boekverkoop', async ({ page }, testInfo) => {
    test.setTimeout(120_000);
    const { link } = invite(testInfo);
    await authenticator(page, { transport: 'internal' });

    await page.goto(link);
    await page.getByRole('button', { name: 'Passkey aanmaken' }).click();
    await page.getByRole('button', { name: 'Downloaden' }).click();
    await page.getByRole('button', { name: 'Verder naar OpenCash' }).click();
    await page.getByRole('link', { name: 'Instellingen' }).click();
    await clickThrough(page.getByRole('link', { name: 'Btw en vpb' }));

    await expect(page.getByRole('heading', { level: 2, name: 'Btw en vpb' })).toBeVisible();
    await expect(page.getByText('Niet btw-plichtig', { exact: true })).toBeVisible();
    await expect(page.getByText('Vanaf het begin')).toBeVisible();
    // Without the btw-plicht only the vpb switch shows.
    await expect(page.getByRole('switch', { name: 'Boekverkoop' })).toHaveCount(0);
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'btw-en-vpb');

    // Nothing is picked beforehand, so saving at once names both fields.
    await page.getByRole('button', { name: 'Wijzigen' }).click();
    await clickThrough(page.getByRole('button', { name: 'Status vastleggen' }));
    await expect(page.getByText('Kies een ingangsdatum.')).toBeVisible();
    await expectNoAxeViolations(page);
    await page.getByRole('button', { name: 'Ingangsdatum' }).click();
    await page.locator('[data-today]').getByRole('button').click();
    await page.getByRole('radio', { name: 'Btw-plichtig', exact: true }).click();
    await clickThrough(page.getByRole('button', { name: 'Status vastleggen' }));
    await expect(page.getByRole('dialog', { name: 'Btw-status' })).toBeHidden();
    await expect(page.getByText('Btw-plichtig', { exact: true })).toBeVisible();

    const boekverkoop = page.getByRole('switch', { name: 'Boekverkoop' });
    await clickThrough(boekverkoop);
    await expect(boekverkoop).toBeChecked();
    await page.reload();
    await expect(page.getByRole('switch', { name: 'Boekverkoop' })).toBeChecked();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'btw-en-vpb-boekverkoop');
});

test('the penningmeester enters the btw-id, which VIES checks and the btw overview names, and the omzetbelastingnummer', async ({
    page,
}, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);

    await page.getByRole('link', { name: 'Instellingen' }).click();
    await clickThrough(page.getByRole('link', { name: 'Btw en vpb' }));
    await expect(page.getByRole('textbox', { name: 'Btw-id' })).toHaveCount(0);
    await page.getByRole('button', { name: 'Wijzigen' }).click();
    await page.getByRole('button', { name: 'Ingangsdatum' }).click();
    await page.locator('[data-today]').getByRole('button').click();
    await page.getByRole('radio', { name: 'Btw-plichtig', exact: true }).click();
    await clickThrough(page.getByRole('button', { name: 'Status vastleggen' }));

    const btwId = page.getByRole('textbox', { name: 'Btw-id' });
    const save = page.getByRole('button', { name: 'Opslaan' });
    await expect(save).toBeDisabled();
    await btwId.fill('NL12345678B01');
    await clickThrough(save);
    await expect(page.getByText('Vul het btw-id in als NL, 9 cijfers, B en 2 cijfers')).toBeVisible();
    await expect(btwId).toHaveAttribute('aria-invalid', 'true');
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'btw-id-fout');

    await btwId.fill('NL123456789B01');
    await clickThrough(save);
    await expect(page.getByText('Vul het btw-id in als NL, 9 cijfers, B en 2 cijfers')).toHaveCount(0);
    await expect(page.getByText('VIES is niet bereikbaar. Het btw-id is opgeslagen.')).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'btw-id-vies-niet-bereikbaar');

    const number = page.getByRole('textbox', { name: 'Omzetbelastingnummer' });
    await number.fill('123456789B01');
    await clickThrough(save);
    await expect(page.getByText('de 9 cijfers voor de B halen de elfproef niet')).toBeVisible();
    await expect(number).toHaveAttribute('aria-invalid', 'true');
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'omzetbelastingnummer-fout');
    await number.fill('123456782B01');
    const saved = page.waitForResponse(
        (response) => response.url().endsWith('/settings/btw') && response.request().method() === 'GET',
    );
    await save.click();
    await saved;
    await expect(page.getByText('de 9 cijfers voor de B halen de elfproef niet')).toHaveCount(0);
    await page.reload();
    await expect(page.getByRole('textbox', { name: 'Omzetbelastingnummer' })).toHaveValue('123456782B01');
    await expect(page.getByRole('textbox', { name: 'Btw-id' })).toHaveValue('NL123456789B01');
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'btw-id');

    await page.goto('/rapporten/btw');
    await expect(page.getByText('Btw-id NL123456789B01')).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'btw-overzicht-btw-id');
});

test('a vereniging in the KOR gets the btw-id field', async ({ page }, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);

    await page.getByRole('link', { name: 'Instellingen' }).click();
    await clickThrough(page.getByRole('link', { name: 'Btw en vpb' }));
    await expect(page.getByRole('textbox', { name: 'Btw-id' })).toHaveCount(0);
    await page.getByRole('button', { name: 'Wijzigen' }).click();
    await page.getByRole('button', { name: 'Ingangsdatum' }).click();
    await page.locator('[data-today]').getByRole('button').click();
    await page.getByRole('radio', { name: 'KOR', exact: true }).click();
    await clickThrough(page.getByRole('button', { name: 'Status vastleggen' }));

    await expect(page.getByRole('textbox', { name: 'Btw-id' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'btw-id-kor');
});
