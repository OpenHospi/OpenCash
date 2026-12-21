// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { clickThrough, screenshot, signInAsPenningmeester } from './session';

test('the penningmeester ticks the year-end checklist and sets the term of the jaarstukken', async ({
    page,
}, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);

    await clickThrough(page.getByRole('link', { name: 'Jaarafsluiting' }));
    await expect(page.getByRole('heading', { level: 1, name: 'Jaarafsluiting 2026-2027' })).toBeVisible();
    await expect(page.getByText('Jaarstukken uiterlijk 29 feb 2028 op de ALV')).toBeVisible();
    await expect(page.getByText('0 in Te verwerken')).toBeVisible();
    await expectNoAxeViolations(page);

    const kas = page.getByRole('checkbox', { name: 'Kas geteld' });
    await clickThrough(kas);
    await expect(kas).toBeChecked();
    await page.reload();
    await expect(page.getByRole('checkbox', { name: 'Kas geteld' })).toBeChecked();

    await page.getByRole('button', { name: 'Termijn' }).click();
    const dialog = page.getByRole('dialog');
    await dialog.getByRole('spinbutton', { name: 'Maanden na het boekjaar volgens de statuten' }).fill('4');
    await clickThrough(dialog.getByRole('button', { name: 'Opslaan' }));
    await expect(dialog).toHaveCount(0);
    await expect(page.getByText('Jaarstukken uiterlijk 31 dec 2027 op de ALV')).toBeVisible();

    // The penningmeester rewrites the grondslagen OpenCash proposes.
    await page.getByRole('button', { name: 'Grondslagen aanpassen' }).click();
    const policies = page.getByRole('dialog');
    await policies.getByRole('textbox', { name: 'Grondslagen' }).fill('Synthetisch: alles tegen verkrijgingsprijs.');
    await expectNoAxeViolations(page);
    await clickThrough(policies.getByRole('button', { name: 'Opslaan' }));
    await expect(policies).toHaveCount(0);
    await expect(page.getByText('Synthetisch: alles tegen verkrijgingsprijs.')).toBeVisible();

    await page.getByRole('button', { name: 'Boekjaar afsluiten' }).click();
    const close = page.getByRole('alertdialog');
    await expect(close.getByRole('textbox', { name: '4 punten staan nog open. Waarom toch afsluiten?' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'jaarafsluiting-afsluiten');
    await close.getByRole('button', { name: 'Annuleren' }).click();
    await expect(close).toHaveCount(0);
    await screenshot(page, testInfo, 'jaarafsluiting');

    await page.getByRole('button', { name: 'Exporteren' }).click();
    const download = page.waitForEvent('download');
    await page.getByRole('menuitem', { name: 'PDF' }).click();
    expect((await download).suggestedFilename()).toBe('Jaarstukken 2026-2027.pdf');

    // The open points only warn: with a reason the boekjaar closes.
    await page.getByRole('button', { name: 'Boekjaar afsluiten' }).click();
    await close
        .getByRole('textbox', { name: '4 punten staan nog open. Waarom toch afsluiten?' })
        .fill('Synthetisch: de kascommissie telt de kas in januari');
    await clickThrough(close.getByRole('button', { name: 'Boekjaar afsluiten' }));
    await expect(close).toHaveCount(0);
    await expect(page.getByRole('button', { name: 'Boekjaar afsluiten' })).toHaveCount(0);
});
