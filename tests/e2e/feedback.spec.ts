// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { devices, expect, type Page, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { screens } from './screens';

// Each test opens its own fixture page, so Playwright may spread them over workers and shards.
test.describe.configure({ mode: 'parallel' });

// Every fixture screen in the app's frame; the signup, the MCP consent, the takeover, the e-mail
// confirmation link and the admin dashboard stand outside it and have no user menu.
const appScreens = screens.filter(
    ({ path }) =>
        path.startsWith('/_fixtures/') &&
        !/^\/_fixtures\/(aanmelden|koppelen|overnemen|beheer|account\/e-mail)/.test(path),
);

// The synthetic people and counterparties of the fixtures, and the shapes of an amount, an IBAN and
// an e-mail address.
const names = [
    'Sam de Penningmeester',
    'Robin de Voorzitter',
    'Eva Visser',
    'Kim van de Kascommissie',
    'Noa de Aspirant',
    'Noor Jansen',
    'Lars de Boer',
    'Jip de Secretaris',
    'Drukkerij Voorbeeld',
    'Supermarkt Fictief',
];
const personal = [
    /€/,
    /\d,\d{2}\b/,
    /\b[A-Z]{2}\d{2} ?[A-Z]{4}/,
    /[\w.+-]+@[\w-]+\.\w+/,
    ...names.map((name) => new RegExp(name)),
];

/** Answers the browser's Sentry envelopes, which go to the app's own address in the e2e build. */
async function catchEnvelopes(page: Page) {
    const envelopes: string[] = [];
    await page.route('**/api/0/envelope/**', async (route) => {
        envelopes.push(route.request().postData() ?? '');
        await route.fulfill({ status: 200, contentType: 'application/json', body: '{}' });
    });
    return envelopes;
}

/** Opens "Probleem melden" from the user menu and waits for the form. */
async function openReport(page: Page) {
    await page.locator('[data-sidebar=footer]').getByRole('button').click();
    await page.getByRole('menuitem', { name: 'Probleem melden' }).click();
    const form = page.locator('#sentry-feedback').getByRole('dialog');
    await expect(form.getByRole('heading', { name: 'Probleem melden' })).toBeVisible();
    return form;
}

/** Lists what a person sees on the page: every legible text, field value and picture, with whether it is safe chrome. */
function legible(page: Page) {
    return page.evaluate(() => {
        const seen = (element: Element) =>
            element.checkVisibility({ opacityProperty: true, visibilityProperty: true }) &&
            element.getBoundingClientRect().width > 0;
        const painted = (element: Element, text: boolean) => {
            const style = getComputedStyle(element);
            const colour =
                element instanceof SVGElement
                    ? style.fill
                    : text
                      ? style.webkitTextFillColor || style.color
                      : style.color;
            return !/rgba\(0, 0, 0, 0\)|transparent/.test(colour);
        };
        const found: { text: string; safe: boolean }[] = [];
        const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
        for (let node = walker.nextNode(); node; node = walker.nextNode()) {
            const parent = node.parentElement;
            const text = node.textContent?.trim();
            // An SVG draws text only in its text elements; Base UI leaves a "▼" in an icon's svg.
            const drawn = !(parent instanceof SVGElement) || parent instanceof SVGTextContentElement;
            if (text && parent && drawn && seen(parent) && painted(parent, true)) {
                found.push({ text, safe: parent.closest('[data-feedback-safe]') !== null });
            }
        }
        for (const field of document.querySelectorAll<HTMLInputElement | HTMLTextAreaElement>('input, textarea')) {
            if (field.type !== 'hidden' && field.value && seen(field) && painted(field, true)) {
                found.push({ text: field.value, safe: false });
            }
        }
        for (const picture of document.querySelectorAll('img, video, canvas, iframe, embed, object')) {
            if (seen(picture) && picture.closest('[data-feedback-safe]') === null) {
                found.push({ text: `<${picture.localName}>`, safe: false });
            }
        }
        return found;
    });
}

for (const { slug, path } of appScreens) {
    test(`reporting a problem on the ${slug} screen masks everything but the chrome`, async ({ page }) => {
        await catchEnvelopes(page);
        await page.goto(path);
        await page.locator('h1').first().waitFor();
        const before = await legible(page);

        const form = await openReport(page);
        await expect(page.locator('html')).toHaveAttribute('data-masked', '');
        const masked = await legible(page);
        expect(masked.filter(({ safe }) => !safe)).toEqual([]);
        expect(masked.filter(({ text }) => personal.some((pattern) => pattern.test(text)))).toEqual([]);

        await form.getByRole('button', { name: 'Annuleren' }).click();
        await expect(form).toBeHidden();
        await expect(page.locator('html')).not.toHaveAttribute('data-masked');
        // Colours fade back in with the page's own transitions.
        await expect.poll(() => legible(page)).toEqual(before);
    });
}

test('the report form asks only for the message, with the hint, and passes the axe scan', async ({ page }) => {
    await catchEnvelopes(page);
    await page.goto('/_fixtures/boekingen');
    await page.locator('[data-sidebar=footer]').getByRole('button').click();
    await expectNoAxeViolations(page);
    await page.getByRole('menuitem', { name: 'Probleem melden' }).click();
    const form = page.locator('#sentry-feedback').getByRole('dialog');
    await expect(form.getByRole('textbox')).toHaveCount(1);
    await expect(form.getByLabel('Wat ging er mis?')).toHaveAccessibleDescription('Noem geen namen of bedragen.');
    await expect(form.getByRole('button', { name: 'Schermafbeelding toevoegen' })).toBeVisible();
    await expectNoAxeViolations(page);
});

test.describe('on a phone', () => {
    const { userAgent, viewport } = devices['Pixel 7'];
    test.use({ userAgent, viewport, hasTouch: true, isMobile: true });

    test('the report goes without a screenshot and carries the user id, the last error and no person', async ({
        page,
    }) => {
        const envelopes = await catchEnvelopes(page);
        await page.goto('/_fixtures/boekingen?zoek=drukwerk');
        await page.getByRole('button', { name: 'Menu in- of uitklappen' }).click();
        const form = await openReport(page);
        await expect(form.getByRole('button', { name: 'Schermafbeelding toevoegen' })).toHaveCount(0);
        await form.getByLabel('Wat ging er mis?').fill('De lijst laadt niet.');
        await form.getByRole('button', { name: 'Versturen' }).click();
        await expect(page.locator('html')).not.toHaveAttribute('data-masked');

        await expect.poll(() => envelopes.find((body) => body.includes('"type":"feedback"'))).toBeTruthy();
        const report = envelopes.find((body) => body.includes('"type":"feedback"')) ?? '';
        const body = report.split('\n')[2];
        const event = JSON.parse(body) as {
            user?: Record<string, unknown>;
            tags?: Record<string, string>;
            contexts: { feedback: Record<string, unknown> };
        };
        expect(event.contexts.feedback.message).toBe('De lijst laadt niet.');
        expect(event.contexts.feedback.url).toMatch(/\/_fixtures\/boekingen$/);
        expect(event.contexts.feedback.name).toBeFalsy();
        expect(event.contexts.feedback.contact_email).toBeFalsy();
        expect(event.user).toEqual({ id: 1 });
        expect(event.tags?.last_event_id).toBeTruthy();
        expect(personal.filter((pattern) => pattern.test(body))).toEqual([]);
    });
});
