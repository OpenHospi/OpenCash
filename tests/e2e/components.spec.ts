// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test, type Page } from './test';

import { expectNoAxeViolations } from './axe';
import { expectPopoverClosed } from './popover';
import { screenshot } from './session';

test.beforeEach(async ({ page }) => {
    await page.goto('/_fixtures/components');
    await expect(page.getByRole('heading', { level: 1, name: 'Onderdelen' })).toBeVisible();
});

test('the frame and the components pass the axe scan', async ({ page }) => {
    await expectNoAxeViolations(page);
    await expect(page.getByRole('main')).toHaveCount(1);
    await expect(page.locator('[data-sidebar=sidebar]').getByRole('link', { name: 'Onderdelen' })).toHaveAttribute(
        'aria-current',
        'page',
    );
    await expect(page.locator('a[aria-current=page]')).toHaveCount(1);
    await expect(page).toHaveTitle(/^Onderdelen/);
});

test('dates and amounts follow the language', async ({ page }) => {
    const row = page.getByRole('row', { name: /Drukwerk/ });
    await expect(row).toContainText('02-03-2026');
    await expect(row).toContainText('-€ 12,50');

    const amount = page.getByRole('textbox', { name: 'Bedrag' });
    await amount.fill('1250');
    await amount.blur();
    await expect(amount).toHaveValue('1.250,00');
});

test('the date picker works with the keyboard and in Dutch', async ({ page }) => {
    const trigger = page.getByRole('button', { name: 'Datum' });
    await expect(trigger).toHaveText('Kies een datum');
    await trigger.focus();
    await page.keyboard.press('Enter');
    await expect(page.getByRole('grid')).toBeVisible();
    const month = new Intl.DateTimeFormat('nl', { month: 'long' }).format(new Date());
    await expect(page.getByRole('dialog')).toContainText(month);
    await expectNoAxeViolations(page);
    await page.keyboard.press('Escape');
    await expectPopoverClosed(page, trigger);
});

test('the command dialog filters its items as you type', async ({ page }) => {
    await page.getByRole('button', { name: /Command openen/ }).click();
    const dialog = page.getByRole('dialog', { name: 'Snel naar' });
    await expect(dialog.getByRole('option')).toHaveText(['Overzicht', 'Rapporten']);
    await expectNoAxeViolations(page);
    await dialog.getByPlaceholder('Typ een scherm').fill('rap');
    await expect(dialog.getByRole('option')).toHaveText(['Rapporten']);
    await dialog.getByPlaceholder('Typ een scherm').fill('xyz');
    // Nothing to choose; the empty text is the listbox's one disabled option, so it is read out.
    await expect(dialog.getByRole('option', { disabled: false })).toHaveCount(0);
    await expect(dialog.getByRole('option', { disabled: true })).toHaveText('Niets gevonden.');
    await expectNoAxeViolations(page);
});

for (const size of [
    { width: 1366, height: 768 },
    { width: 1920, height: 1080 },
]) {
    test(`the sidebar stays put while the page scrolls at ${size.width}x${size.height}`, async ({ page }) => {
        await page.setViewportSize(size);
        await page.mouse.wheel(0, 5000);
        await page.waitForFunction(() => window.scrollY > 0 || document.documentElement.scrollHeight <= innerHeight);
        const box = await page.locator('[data-slot=sidebar-container]').boundingBox();
        expect(box).toMatchObject({ y: 0, height: size.height });
        expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(size.width);
    });
}

test('the sidebar collapses to icons and back', async ({ page }) => {
    const toggle = page.locator('[data-sidebar=trigger]');
    await expect(toggle).toHaveAccessibleName('Menu in- of uitklappen');
    await toggle.click();
    await expect(page.getByRole('link', { name: 'Overzicht', exact: true })).toBeVisible();
    await expect(page.locator('[data-slot=sidebar][data-state=collapsed]')).toHaveCount(1);
    await expectNoAxeViolations(page);
    await toggle.click();
    await expect(page.locator('[data-slot=sidebar][data-state=expanded]')).toHaveCount(1);
});

test('the skip link moves the focus to the page content', async ({ page }) => {
    await page.keyboard.press('Tab');
    await expect(page.getByRole('link', { name: 'Naar de inhoud' })).toBeFocused();
    await page.keyboard.press('Enter');
    await expect(page.getByRole('main')).toBeFocused();
});

test('an account is found by number or name with the keyboard', async ({ page }) => {
    const search = page.getByRole('combobox', { name: 'Rekening' });
    await search.focus();
    await page.keyboard.type('1000');
    await expect(page.getByRole('option')).toHaveText(['1000 Kas']);
    await expectNoAxeViolations(page);
    await page.keyboard.press('ArrowDown');
    await page.keyboard.press('Enter');
    await expect(search).toHaveValue('1000  Kas');
    await page.keyboard.press('Tab');
    await expect(page.getByRole('textbox', { name: 'Bedrag' })).toBeFocused();

    await search.fill('CONTRIBUTIE');
    await expect(page.getByRole('option', { name: '8000 Contributie' })).toBeVisible();
    await expect(page.getByRole('group', { name: 'Opbrengsten' })).toBeVisible();
    await search.fill('xyz');
    await expect(page.getByText('Geen rekening gevonden')).toBeVisible();
    await page.keyboard.press('Escape');
    await page.getByRole('button', { name: 'Wissen' }).click();
    await expect(search).toHaveValue('');
});

for (const digits of [4, 6]) {
    test(`the account list lines up with ${digits}-digit numbers`, async ({ page }) => {
        await page.goto(`/_fixtures/components?digits=${digits}`);
        await page.getByRole('combobox', { name: 'Rekening' }).fill('kas');
        await expect(page.getByRole('option', { name: /Kas Almanakcommissie/ })).toContainText('Almanakcommissie');
        await page.getByRole('combobox', { name: 'Rekening' }).fill('');
        await expect(page.getByRole('option').first()).toBeVisible();
        // The server's own list decides the count, so a change to the default chart moves it along.
        const accounts = await page
            .locator('script[data-page="app"]')
            .evaluate((script) => (JSON.parse(script.textContent ?? '{}').props.accounts as unknown[]).length);
        expect(accounts).toBeGreaterThan(0);
        expect(await page.getByRole('option').count()).toBe(accounts);
        const starts = await page
            .getByRole('option')
            .evaluateAll((options) =>
                options
                    .slice(0, 12)
                    .map((option) => Math.round(option.querySelectorAll('span')[1].getBoundingClientRect().x)),
            );
        expect(new Set(starts).size).toBe(1);
        await expect(page.getByRole('option').first().locator('span').first()).toHaveText(/^\d+$/);
        expect((await page.getByRole('option').first().locator('span').first().textContent())?.length).toBe(digits);
    });
}

// The first day of the month the calendar opens on, as the form sends it.
function firstOfThisMonth() {
    const today = new Date();
    return `${today.getFullYear()}-${String(today.getMonth() + 1).padStart(2, '0')}-01`;
}

async function fillTheForm(page: Page) {
    const date = page.getByRole('button', { name: 'Datum' });
    await date.click();
    await page.locator(`[data-day="${firstOfThisMonth()}"] button`).click();
    await expectPopoverClosed(page, date);
    await page.getByRole('combobox', { name: 'Rekening' }).fill('1000');
    await page.getByRole('option', { name: '1000 Kas' }).click();
    await page.getByRole('textbox', { name: 'Bedrag' }).fill('1.250,00');
}

test('the form submits the amount in whole cents', async ({ page }) => {
    // The id the fixture gives 1000 Kas: its row in the default chart.
    const kas = await page.evaluate(() =>
        String(
            (
                JSON.parse(document.querySelector('script[data-page]')?.textContent ?? '{}') as {
                    props: { accounts: { value: number; number: string }[] };
                }
            ).props.accounts.find((account) => account.number === '1000')?.value,
        ),
    );
    await fillTheForm(page);

    const request = page.waitForRequest((request) => request.method() === 'PUT');
    await page.route('**/_fixtures/components', (route) =>
        route.request().method() === 'PUT' ? route.abort() : route.continue(),
    );
    await page.getByRole('button', { name: 'Boeken' }).click();
    expect((await request).postDataJSON()).toEqual({ date: firstOfThisMonth(), account: kas, amount: '125000' });
});

test('an amount field tidies what it can read', async ({ page }) => {
    const amount = page.getByRole('textbox', { name: 'Bedrag' });
    await amount.pressSequentially('1.222,0220');
    await expect(amount).toHaveValue('1.222,02');

    await amount.fill('');
    await amount.evaluate((field) => {
        const data = new DataTransfer();
        data.setData('text', '1,005');
        field.dispatchEvent(new ClipboardEvent('paste', { clipboardData: data, bubbles: true, cancelable: true }));
    });
    await amount.blur();
    await expect(amount).toHaveValue('1,01');

    await amount.fill('');
    await amount.pressSequentially('12.5');
    await amount.blur();
    await expect(amount).toHaveValue('12,50');
    await expect(amount).not.toHaveAttribute('aria-invalid', 'true');
    await screenshot(page, test.info(), 'bedrag-opgeschoond');
});

test('a refused amount says what to fix', async ({ page }) => {
    const amount = page.getByRole('textbox', { name: 'Bedrag' });
    await amount.fill('1.2.5');
    await amount.blur();
    await expect(page.getByText('Vul een bedrag in euro in, zoals 12,50 of 1.250,00.')).toBeVisible();
    await expect(amount).toHaveAttribute('aria-invalid', 'true');
    await expectNoAxeViolations(page);
});

test("the server's errors appear at their field", async ({ page }) => {
    const current = await page.evaluate(() => document.querySelector('script[data-page]')?.textContent ?? '');
    const pageObject = JSON.parse(current) as { props: Record<string, unknown> };
    await page.route('**/_fixtures/components', (route) =>
        route.fulfill({
            headers: { 'X-Inertia': 'true', 'Content-Type': 'application/json' },
            body: JSON.stringify({ ...pageObject, props: { ...pageObject.props, errors: { amount: 'language' } } }),
        }),
    );
    await fillTheForm(page);
    await page.getByRole('button', { name: 'Boeken' }).click();
    await expect(page.getByText('Kies Nederlands of English.')).toBeVisible();
    await expect(page.getByRole('textbox', { name: 'Bedrag' })).toHaveAttribute('aria-invalid', 'true');
});

test('the user menu works with the keyboard', async ({ page }) => {
    const trigger = page.getByRole('button', { name: /Sam de Penningmeester/ });
    await trigger.focus();
    await page.keyboard.press('Enter');
    await expect(page.getByRole('menuitem', { name: 'Mijn account' })).toBeFocused();
    await expectNoAxeViolations(page);
    await page.keyboard.press('Escape');
    await expect(trigger).toBeFocused();
});

test('on a phone the navigation opens in a drawer', async ({ page }) => {
    await page.setViewportSize({ width: 320, height: 640 });
    await expect(page.getByRole('link', { name: 'Boekingen' })).toBeHidden();
    const trigger = page.locator('[data-sidebar=trigger]');
    await trigger.click();
    await expect(page.getByRole('dialog').getByRole('link', { name: 'Overzicht', exact: true })).toBeVisible();
    await expectNoAxeViolations(page);
    await page.keyboard.press('Escape');
    await expect(trigger).toBeFocused();
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(320);
});
