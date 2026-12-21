// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { test as base, type BrowserContext, type Page } from '@playwright/test';

export * from '@playwright/test';

/**
 * Holds every action on a server-rendered page until React has hydrated it, as a person on a fast
 * connection meets it. React marks each element it hydrates and the top ones last, so the root's
 * last element carries the mark once the whole tree is React's.
 */
async function waitForHydration(page: Page) {
    await page.addLocatorHandler(page.locator('#app[data-server-rendered]:not([data-hydrated])'), async () => {
        await page.waitForFunction(() => {
            const app = document.getElementById('app');
            const root = app?.lastElementChild;
            if (!app || !root || !Object.keys(root).some((key) => key.startsWith('__reactFiber$'))) {
                return false;
            }
            app.setAttribute('data-hydrated', '');
            return true;
        });
    });
}

/** Playwright's `test`, with every page of every context of the worker waiting for hydration. */
export const test = base.extend<object, { hydration: void }>({
    hydration: [
        async ({ browser }, use) => {
            const onPage = (page: Page) => void waitForHydration(page);
            const onContext = (context: BrowserContext) => context.on('page', onPage);
            browser.on('context', onContext);
            await use();
            browser.off('context', onContext);
        },
        { scope: 'worker', auto: true },
    ],
});
