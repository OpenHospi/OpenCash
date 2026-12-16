// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, type Locator, type Page } from '@playwright/test';

/**
 * Waits until every popover is gone and focus is back on its trigger.
 *
 * Base UI returns focus to the trigger only after the close animation (about 150 ms), so a journey
 * that types into the next field straight after picking a date would lose that focus to the trigger.
 */
export async function expectPopoverClosed(page: Page, trigger: Locator) {
    await expect(page.locator('[data-slot=popover-content]')).toHaveCount(0);
    await expect(trigger).toBeFocused();
}
