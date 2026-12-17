// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, type Page } from '@playwright/test';

/** Chooses a language by its own name in the first language menu of the page. */
export async function chooseLanguage(page: Page, name: 'Nederlands' | 'English') {
    await page
        .getByRole('button', { name: /^(Taal kiezen|Choose language)/ })
        .first()
        .click();
    await page.getByRole('menuitemradio', { name }).click();
    await expect(page.locator('html')).toHaveAttribute('lang', name === 'English' ? 'en' : 'nl');
}
