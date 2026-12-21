// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { clickThrough, screenshot, signInAsPenningmeester } from './session';

test('the penningmeester skips an item of Aan de slag and shows it again', async ({ page }, testInfo) => {
    await signInAsPenningmeester(page, testInfo);
    const list = page.getByRole('heading', { level: 2, name: 'Aan de slag' });
    await expect(list).toBeVisible();
    await expect(page.getByRole('link', { name: 'Eerste bankafschrift uploaden' })).toHaveAttribute(
        'href',
        '/te-verwerken',
    );
    const first = page.getByRole('link', { name: 'Overstappen van een ander pakket?' });
    await expect(first).toHaveAttribute('href', '/beginbalans');
    await expect(
        page
            .getByRole('link')
            .filter({ hasText: /^(Overstappen|Boekjaar)/ })
            .first(),
    ).toHaveText('Overstappen van een ander pakket?');
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'aan-de-slag');

    await clickThrough(page.getByRole('button', { name: 'Eerste bankafschrift uploaden overslaan' }));
    await expect(page.getByText('Overgeslagen')).toBeVisible();
    await page.reload();
    await expect(page.getByText('Overgeslagen')).toBeVisible();
    await expect(page.getByRole('button', { name: 'Eerste bankafschrift uploaden overslaan' })).toHaveCount(0);

    await page.goto('/settings/users');
    await clickThrough(page.getByRole('button', { name: 'Opnieuw tonen' }));
    await expect(page.getByRole('button', { name: 'Opnieuw tonen' })).toHaveCount(0);
    await expectNoAxeViolations(page);
    await page.goto('/home');
    await expect(page.getByText('Overgeslagen')).toHaveCount(0);
    await expect(page.getByRole('button', { name: 'Eerste bankafschrift uploaden overslaan' })).toBeVisible();
});
