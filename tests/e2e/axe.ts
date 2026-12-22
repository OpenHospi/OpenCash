// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import AxeBuilder from '@axe-core/playwright';
import { expect, type Page, test } from '@playwright/test';

/**
 * Fails the test on any WCAG 2.0, 2.1 or 2.2 A or AA violation axe finds once the page stands still,
 * in the page's colour scheme and in dark mode, and on anything the page's Content-Security-Policy
 * blocked.
 */
export async function expectNoAxeViolations(page: Page) {
    await expectNoViolationsNow(page);
    // The journeys run in light mode only, so each scan judges the same state in dark mode too;
    // a file the dark project runs again gets its dark scan there.
    const { config, file } = test.info();
    const darkRun = config.projects.find((project) => project.name === 'dark')?.testMatch;
    if (
        (darkRun instanceof RegExp && darkRun.test(file)) ||
        (await page.evaluate(() => matchMedia('(prefers-color-scheme: dark)').matches))
    ) {
        return;
    }
    await page.emulateMedia({ colorScheme: 'dark' });
    try {
        await expectNoViolationsNow(page);
    } finally {
        await page.emulateMedia({ colorScheme: 'light' });
    }
}

async function expectNoViolationsNow(page: Page) {
    // A popup that is still fading in has its text at part opacity, which is no contrast to judge.
    // A spinner never ends and a scroll-driven fade follows the scroll, so only animations on the
    // clock that finish are waited for. A popup that opened this frame starts its transition on the
    // next one, so two frames pass first.
    await page.evaluate(
        () => new Promise<void>((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => resolve()))),
    );
    await page.waitForFunction(() =>
        document
            .getAnimations()
            .every(
                (animation) =>
                    animation.playState !== 'running' ||
                    animation.timeline !== document.timeline ||
                    animation.effect?.getTiming().iterations === Infinity,
            ),
    );
    // Base UI unmounts a closing popup a render after its exit animation ends, and keeps
    // data-ending-style on it until then. A closing combobox list has already lost the
    // aria-controls that names it, so axe would judge a listbox no user can reach.
    await expect(page.locator('[data-ending-style]')).toHaveCount(0);
    const results = await new AxeBuilder({ page })
        .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'])
        .analyze();
    expect(results.violations).toEqual([]);
    const blocked = (await page.consoleMessages())
        .map((message) => message.text())
        .filter((text) => text.includes('Content Security Policy'));
    expect(blocked).toEqual([]);
}
