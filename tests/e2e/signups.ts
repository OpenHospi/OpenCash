// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, type Locator, type Page } from '@playwright/test';

/**
 * Serves the site as it is while the OpenCash team keeps the signup closed. scripts/e2e/serve.sh opens
 * it for the signup journeys, and tests/it/signup.rs shows the server sends `false` on a closed one.
 */
export async function withSignupsClosed(page: Page) {
    await page.route(
        (url) => !url.pathname.startsWith('/build/') && !url.pathname.startsWith('/_'),
        async (route) => {
            if (route.request().resourceType() !== 'document') {
                return route.fallback();
            }
            const response = await route.fetch();
            const body = (await response.text()).replace('"signupsOpen":true', '"signupsOpen":false');
            await route.fulfill({ response, body });
        },
    );
}

/** The cobalt fill that marks the one primary button. */
export async function expectPrimary(button: Locator, primary: boolean) {
    const fill = /(^|\s)bg-primary(\s|$)/;
    await (primary ? expect(button).toHaveClass(fill) : expect(button).not.toHaveClass(fill));
}
