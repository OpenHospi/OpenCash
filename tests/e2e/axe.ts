// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import AxeBuilder from '@axe-core/playwright';
import { expect, type Page } from '@playwright/test';

/**
 * Fails the test on any WCAG 2.0, 2.1 or 2.2 A or AA violation axe finds once the page stands still,
 * and on anything the page's Content-Security-Policy blocked.
 */
export async function expectNoAxeViolations(page: Page) {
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
    const results = await new AxeBuilder({ page })
        .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'])
        .analyze();
    expect(results.violations).toEqual([]);
    const blocked = (await page.consoleMessages())
        .map((message) => message.text())
        .filter((text) => text.includes('Content Security Policy'));
    expect(blocked).toEqual([]);
}
