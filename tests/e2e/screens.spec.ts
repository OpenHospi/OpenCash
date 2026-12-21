// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, type Locator, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { screens } from './screens';
import { clickThrough, screenshot } from './session';

// Each test opens its own fixture page, so Playwright may spread them over workers and shards.
test.describe.configure({ mode: 'parallel' });

for (const { slug, path } of screens) {
    test(`the ${slug} screen has one h1 and passes the axe scan`, async ({ page }) => {
        await page.goto(path);
        await expect(page.getByRole('heading', { level: 1 })).toHaveCount(1);
        await expect(page.getByRole('main')).toHaveCount(1);
        await expectNoAxeViolations(page);
    });

    test(`the ${slug} screen reflows at 320 px`, async ({ page }) => {
        await page.setViewportSize({ width: 320, height: 640 });
        await page.goto(path);
        await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
        expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(320);
    });
}

for (const path of [
    '/_fixtures/boekingen',
    '/_fixtures/boekingen/concepten',
    '/_fixtures/boekingen/terugkerend',
    '/_fixtures/te-verwerken',
    '/_fixtures/declaraties',
    '/_fixtures/declaraties/beoordelen',
    '/_fixtures/documenten',
    '/_fixtures/rekening?nummer=1100',
    '/_fixtures/rapporten/grootboek',
    '/_fixtures/rapporten/saldibalans',
    '/_fixtures/rapporten/btw',
    '/_fixtures/rapporten/reserves',
    '/_fixtures/relaties',
    '/_fixtures/relaties/1',
]) {
    test(`every amount on ${path} is whole on a 390 px phone`, async ({ page }) => {
        await page.setViewportSize({ width: 390, height: 844 });
        await page.goto(path);
        // The amounts are measured once the page drew its heading.
        await page.locator('h1').first().waitFor();
        await page.evaluate(() => document.fonts.ready);
        const cut = await page.evaluate(() =>
            Array.from(document.querySelectorAll('main td, main th'))
                .filter((cell) => cell.textContent?.includes('€') && cell.getBoundingClientRect().width > 0)
                .filter((cell) => {
                    const box = cell.getBoundingClientRect();
                    const wrap = cell.closest('[data-slot=table-container]')?.getBoundingClientRect();
                    return cell.scrollWidth > cell.clientWidth || (wrap !== undefined && box.right > wrap.right + 1);
                })
                .map((cell) => cell.textContent),
        );
        expect(cut).toEqual([]);
    });
}

test('the kostenplaatsen report scrolls sideways on a phone with the kostenplaats column in view', async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto('/_fixtures/rapporten/kostenplaatsen');
    const wrap = page.locator('main [data-slot=table-container]').first();
    await expect(wrap).toHaveCSS('overflow-x', 'auto');
    expect(await wrap.evaluate((w) => w.scrollWidth > w.clientWidth)).toBe(true);
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);

    const place = wrap.getByRole('rowheader', { name: /310 Activiteitencommissie/ });
    const group = wrap.getByRole('columnheader', { name: '300 Commissies' }).locator('span').first();
    const before = await place.boundingBox();
    await expect(place).toHaveCSS('box-shadow', 'none');
    await wrap.evaluate((w) => w.scrollBy({ left: 300 }));
    await expect(wrap).toHaveAttribute('data-scrolled', '');
    await expect(place).not.toHaveCSS('box-shadow', 'none');
    expect((await place.boundingBox())?.x).toBe(before?.x);
    await expect(group).toBeInViewport();
    await expectNoAxeViolations(page);
});

test('the kostenplaatsen report keeps every column in place at 1440 px', async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto('/_fixtures/rapporten/kostenplaatsen');
    await expect(page.getByRole('rowheader', { name: /310 Activiteitencommissie/ })).toHaveCSS('position', 'static');
});

test('the budget card shows the booked amount alone with the budget on its own line', async ({ page }) => {
    for (const width of [390, 1440]) {
        await page.setViewportSize({ width, height: 900 });
        await page.goto('/_fixtures/home');
        const card = page.locator('[data-slot=card]').filter({ hasText: 'Lasten t.o.v. begroting' });
        const title = card.locator('[data-slot=card-title]');
        await expect(title).toHaveText(/^€\s5\.025,90$/);
        const line = card.getByText(/^van €\s8\.700,00 begroot$/);
        await expect(line).toBeVisible();
        const titleBox = await title.boundingBox();
        const lineBox = await line.boundingBox();
        expect(titleBox && lineBox && lineBox.y >= titleBox.y + titleBox.height - 1).toBe(true);
        expect(await line.evaluate((el) => el.getClientRects().length)).toBe(1);
        expect(await line.evaluate((el) => Math.round(el.getBoundingClientRect().height))).toBeLessThan(24);
        await expect(card.getByRole('progressbar')).toBeVisible();
    }
});

for (const mail of ['uitnodiging', 'boekjaar-heropend', 'code', 'aanmelding', 'kvk-uittreksel']) {
    for (const lang of ['nl', 'en']) {
        const path = `/_fixtures/mail/${mail}?lang=${lang}`;
        test(`the e-mail ${path} has the OpenCash logo and passes the axe scan`, async ({ page }) => {
            await page.goto(path);
            await expect(page.locator('html')).toHaveAttribute('lang', lang);
            await expect(page.getByRole('img', { name: 'OpenCash' })).toHaveCount(1);
            expect(
                await page.getByRole('img', { name: 'OpenCash' }).evaluate((img: HTMLImageElement) => img.naturalWidth),
            ).toBeGreaterThan(0);
            await expect(page.getByRole('heading', { level: 1 })).toHaveCount(1);
            await expectNoAxeViolations(page);
        });

        test(`the e-mail ${path} reflows at 320 px`, async ({ page }) => {
            await page.setViewportSize({ width: 320, height: 640 });
            await page.goto(path);
            expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(320);
        });
    }
}

test('the signup code takes six digits and waits before a new code', async ({ page }) => {
    await page.goto('/_fixtures/aanmelden?stap=4');
    const code = page.getByRole('textbox', { name: 'Code uit de e-mail' });
    await code.pressSequentially('12a3456');
    await expect(code).toHaveValue('123456');
    await expect(page.getByRole('button', { name: 'Nieuwe code sturen' })).toBeDisabled();
});

test('a wrong signup code says how many attempts are left', async ({ page }) => {
    await page.goto('/_fixtures/aanmelden?stap=4');
    const current = await page.evaluate(() => document.querySelector('script[data-page]')?.textContent ?? '');
    const pageObject = JSON.parse(current) as { props: Record<string, unknown> };
    // The server answers a wrong code with the code page again, its attempts and the field's error.
    await page.route('**/aanmelden/code', (route) =>
        route.fulfill({
            headers: { 'X-Inertia': 'true', 'Content-Type': 'application/json' },
            body: JSON.stringify({
                ...pageObject,
                props: {
                    ...pageObject.props,
                    code: { attemptsLeft: 2, expired: false, resendIn: 42 },
                    errors: { code: 'signupCodeWrong|2' },
                },
            }),
        }),
    );
    const code = page.getByRole('textbox', { name: 'Code uit de e-mail' });
    await code.pressSequentially('123456');
    await page.getByRole('button', { name: 'Volgende' }).click();
    await expect(code).toHaveAttribute('aria-invalid', 'true');
    await expect(code).toHaveAccessibleDescription(/Nog 2 pogingen/);
});

test('the passkey step follows the code step of the signup', async ({ page }) => {
    await page.goto('/_fixtures/aanmelden?stap=5');
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('Passkey');
    await expect(page.getByRole('button', { name: 'Passkey aanmaken' })).toBeVisible();
});

test('only the penningmeester gets the review actions of a waiting declaratie', async ({ page }) => {
    await page.goto('/_fixtures/declaraties/19');
    await expect(page.getByRole('button', { name: 'Goedkeuren' })).toBeVisible();
    await expect(page.getByText('NL13 TEST 0123 4567 89')).toBeVisible();
    await page.goto('/_fixtures/declaraties/19?role=declaratieIndiener');
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('Declaratie 19');
    await expect(page.getByText('NL13 •••• •••• ••67 89')).toBeVisible();
    await expect(page.getByText('NL13 TEST 0123 4567 89')).toHaveCount(0);
    await expect(page.getByRole('button', { name: 'Goedkeuren' })).toHaveCount(0);
    await page.goto('/_fixtures/declaraties/14');
    await expect(page.getByRole('button', { name: 'Goedkeuren' })).toHaveCount(0);
});

test('a declaratie opens its page from its row', async ({ page }) => {
    await page.goto('/_fixtures/declaraties');
    await clickThrough(page.getByRole('link', { name: 'Declaratie Treinkaartje sponsorgesprek openen' }));
    await expect(page).toHaveURL(/\/_fixtures\/declaraties\/17$/);
});

test('the signup waits for the recovery codes to be kept', async ({ page, context }) => {
    await context.grantPermissions(['clipboard-read', 'clipboard-write']);
    await page.goto('/_fixtures/aanmelden?stap=6');
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('Bewaar je herstelcodes');
    const next = page.getByRole('button', { name: 'Verder naar OpenCash' });
    await expect(next).toHaveAttribute('aria-disabled', 'true');
    await page.getByRole('button', { name: 'Kopiëren' }).click();
    await expect(page.getByRole('status')).toHaveText('Gekopieerd.');
    await expect(next).not.toHaveAttribute('aria-disabled', 'true');
});

for (const width of [320, 390]) {
    test(`no recovery code wraps at ${width} px`, async ({ page }) => {
        await page.setViewportSize({ width, height: 844 });
        await page.goto('/_fixtures/aanmelden?stap=6');
        const codes = page.getByRole('list', { name: 'Herstelcodes' }).getByRole('listitem');
        await expect(codes.first()).toBeVisible();
        for (const code of await codes.all()) {
            // The lines the text takes, counted by their tops: one line, never two.
            const lines = await code.evaluate((el) => {
                const range = document.createRange();
                range.selectNodeContents(el);
                return new Set([...range.getClientRects()].map((rect) => Math.round(rect.top))).size;
            });
            expect(lines).toBe(1);
            expect(await code.evaluate((el) => el.scrollWidth <= el.clientWidth)).toBe(true);
        }
        expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(width);
    });
}

test('a kostenplaats in the report opens to its subkostenplaatsen', async ({ page }) => {
    await page.goto('/_fixtures/rapporten/kostenplaatsen');
    const gala = page.getByRole('link', { name: '310.01 Gala' });
    await expect(gala).toBeHidden();
    await expect(page.getByRole('row', { name: /330 Lustrumcommissie Inactief/ })).toContainText('€ 0,00');
    await page.getByRole('button', { name: 'Subkostenplaatsen van Activiteitencommissie' }).click();
    await expect(page.getByRole('link', { name: 'Zonder subkostenplaats' })).toBeVisible();
    await clickThrough(gala);
    await expect(page).toHaveURL(/kostenplaatsen\/3\?subkostenplaats(\[\]|%5B%5D)=3$/);
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('310 Activiteitencommissie');
    await expect(page.getByRole('button', { name: /^Subkostenplaats/ })).toContainText('310.01 Gala');
    await expect(page.getByText('2 regels', { exact: true })).toBeVisible();
});

test('the subkostenplaats of a line follows its kostenplaats and leaves out inactive ones', async ({ page }) => {
    await page.goto('/_fixtures/boekingen/nieuw?soort=uit&state=split');
    const subkostenplaats = page.getByRole('combobox', { name: 'Subkostenplaats Regel 1' });
    await expect(subkostenplaats).toHaveValue('310.01 Gala');
    await subkostenplaats.click();
    await expect(page.getByRole('option', { name: '310.02 Introweek' })).toBeVisible();
    await expect(page.getByRole('option', { name: /Kerstdiner/ })).toHaveCount(0);
    await page.keyboard.press('Escape');
    const kostenplaats = page.getByRole('combobox', { name: 'Kostenplaats Regel 1', exact: true });
    await kostenplaats.fill('33');
    await expect(page.getByRole('option')).toHaveCount(0);
    await kostenplaats.fill('210');
    await expect(page.getByRole('option')).toHaveCount(1);
    await page.getByRole('option', { name: '210 Borrel' }).click();
    await expect(subkostenplaats).toHaveValue('');
    await subkostenplaats.click();
    await expect(page.getByRole('option', { name: '210.01 Borrel november' })).toBeVisible();
    await expect(page.getByRole('option', { name: /Gala/ })).toHaveCount(0);
    await page.getByRole('option', { name: '210.01 Borrel november' }).click();
    await subkostenplaats.locator('xpath=..').getByRole('button', { name: 'Wissen' }).click();
    await expect(subkostenplaats).toHaveValue('');
    await kostenplaats.fill('410');
    await page.getByRole('option', { name: '410 Huisvesting' }).click();
    await expect(subkostenplaats).toHaveCount(0);
});

test('a compact line shows a subkostenplaats only under a kostenplaats that has them', async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto('/_fixtures/boekingen/nieuw?soort=uit&document=d1&state=drie');
    const sub = (line: number) => page.getByRole('combobox', { name: `Subkostenplaats Regel ${line}` });
    await expect(sub(1)).toHaveValue('310.01 Gala');
    await expect(sub(2)).toHaveCount(0);
    await expect(sub(3)).toHaveValue('');
    // Beside the document the line is compact: the subkostenplaats sits under its kostenplaats.
    const kostenplaats = await page.getByRole('combobox', { name: 'Kostenplaats Regel 1', exact: true }).boundingBox();
    const under = await sub(1).boundingBox();
    expect(under && kostenplaats && under.y > kostenplaats.y + kostenplaats.height).toBe(true);
    // Every compact line shows its labels.
    const shown = await page
        .locator('label', { hasText: /^Categorie$/ })
        .evaluateAll((labels) => labels.filter((label) => label.getBoundingClientRect().height > 1).length);
    expect(shown).toBe(3);

    const second = page.getByRole('combobox', { name: 'Kostenplaats Regel 2', exact: true });
    await second.fill('310');
    await page.getByRole('option', { name: '310 Activiteitencommissie' }).click();
    await expect(sub(2)).toHaveValue('');
    const third = page.getByRole('combobox', { name: 'Kostenplaats Regel 3', exact: true });
    await third.fill('410');
    await page.getByRole('option', { name: '410 Huisvesting' }).click();
    await expect(sub(3)).toHaveCount(0);
    await expectNoAxeViolations(page);
});

test('a wide line has the subkostenplaats column only while a kostenplaats has them', async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto('/_fixtures/boekingen/nieuw?soort=uit&state=drie');
    const header = page.locator('[aria-hidden] > span', { hasText: /^Subkostenplaats$/ });
    await expect(header).toBeVisible();
    // A wide line keeps its fields on one row.
    const category = await page.getByRole('combobox', { name: 'Categorie Regel 1' }).boundingBox();
    const amount = await page.getByRole('textbox', { name: 'Bedrag incl. btw Regel 1' }).boundingBox();
    expect(category && amount && Math.abs(category.y - amount.y) < 4).toBe(true);
    await expectNoAxeViolations(page);
    for (const line of [1, 3]) {
        await page.getByRole('combobox', { name: `Kostenplaats Regel ${line}`, exact: true }).fill('410');
        await page.getByRole('option', { name: '410 Huisvesting' }).click();
    }
    await expect(header).toHaveCount(0);
    await expect(page.getByRole('combobox', { name: /Subkostenplaats/ })).toHaveCount(0);
});

for (const { width, height, path } of [
    { width: 1024, height: 700, path: '/_fixtures/boekingen/nieuw?soort=uit&document=d1&state=drie' },
    { width: 390, height: 844, path: '/_fixtures/boekingen/nieuw?soort=uit&state=drie' },
]) {
    test(`at ${width} px the lines keep "Regel toevoegen" in view and focus a new line`, async ({ page }) => {
        await page.setViewportSize({ width, height });
        await page.goto(path);
        const add = page.getByRole('button', { name: 'Regel toevoegen' });
        for (let line = 4; line <= 7; line++) {
            await add.click();
            const category = page.getByRole('combobox', { name: `Categorie Regel ${line}` });
            await expect(category).toBeFocused();
            const field = await category.boundingBox();
            const footer = await add.boundingBox();
            // The sticky footer never covers the field that has the focus.
            expect(field && footer && field.y + field.height <= footer.y).toBe(true);
        }
        await page.getByRole('combobox', { name: 'Categorie Regel 2' }).scrollIntoViewIfNeeded();
        await expect(add).toBeInViewport();
        await expect(page.getByText('Totaal', { exact: true })).toBeInViewport();
        expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
        await expectNoAxeViolations(page);
    });
}

for (const width of [390, 320]) {
    for (const { form, path, fields } of [
        {
            form: 'geld uit',
            path: '/_fixtures/boekingen/nieuw?soort=uit&state=drie',
            fields: ['Categorie', 'Kostenplaats', 'Subkostenplaats', 'Btw', 'Bedrag incl. btw', 'Btw-bedrag'],
        },
        {
            form: 'geld uit without btw',
            path: '/_fixtures/boekingen/nieuw?soort=uit&state=drie&btw=nee',
            fields: ['Categorie', 'Kostenplaats', 'Subkostenplaats', 'Bedrag'],
        },
        {
            form: 'memoriaal',
            path: '/_fixtures/boekingen/nieuw?soort=memoriaal',
            fields: ['Rekening', 'Debet', 'Credit'],
        },
    ]) {
        test(`at ${width} px a ${form} line stacks its fields and the kinds fit`, async ({ page }) => {
            await page.setViewportSize({ width, height: 844 });
            await page.goto(path);
            const boxes = [];
            for (const field of fields) {
                const name = `${field} Regel 1`;
                const control = page
                    .getByRole('combobox', { name, exact: true })
                    .or(page.getByRole('textbox', { name, exact: true }));
                await expect(control).toBeVisible();
                // The cell of the line that holds the field.
                const box = await control.evaluate((input) => {
                    let cell: Element = input;
                    while (cell.parentElement && !cell.parentElement.matches('fieldset[id]')) cell = cell.parentElement;
                    const { y, height, width } = cell.getBoundingClientRect();
                    return { y, height, width };
                });
                boxes.push({ field, ...box });
                // The value is never cut off.
                expect(await control.evaluate((input) => input.scrollWidth <= input.clientWidth), field).toBe(true);
            }
            // One field a row, each as wide as the line, in the order of the wide row.
            const line = await page
                .getByRole('group', { name: 'Regel 1', exact: true })
                .evaluate((group) => group.getBoundingClientRect().toJSON() as DOMRect);
            for (const [index, box] of boxes.entries()) {
                const previous = boxes[index - 1];
                if (previous) expect(box.y, box.field).toBeGreaterThanOrEqual(previous.y + previous.height);
                expect(Math.abs(box.width - line.width), box.field).toBeLessThan(2);
            }
            // No kind is cut off: every tab shows its whole label inside the window.
            for (const tab of await page.getByRole('tab').all()) {
                const fits = await tab.evaluate(
                    (element) =>
                        element.scrollWidth <= element.clientWidth &&
                        element.getBoundingClientRect().right <= innerWidth,
                );
                expect(fits, await tab.innerText()).toBe(true);
            }
            expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
            await expectNoAxeViolations(page);
        });
    }
}

test('without subkostenplaatsen the lines have no subkostenplaats', async ({ page }) => {
    await page.goto('/_fixtures/boekingen/nieuw?soort=uit&state=split&subkostenplaatsen=uit');
    await expect(page.getByRole('combobox', { name: 'Kostenplaats Regel 1', exact: true })).toBeVisible();
    await expect(page.getByRole('combobox', { name: /Subkostenplaats/ })).toHaveCount(0);
});

test('the penningmeester sets the account and kostenplaats when approving', async ({ page }) => {
    await page.goto('/_fixtures/declaraties/19');
    await page.getByRole('button', { name: 'Goedkeuren', exact: true }).click();
    const approve = page.getByRole('form', { name: 'Goedkeuren en boeken' });
    await expect(approve.getByRole('combobox', { name: 'Rekening' })).toBeVisible();
    await expect(approve.getByRole('combobox', { name: 'Kostenplaats', exact: true })).toBeVisible();
    await expect(approve.getByRole('combobox', { name: 'Subkostenplaats' })).toHaveCount(0);
    await approve.getByRole('combobox', { name: 'Kostenplaats', exact: true }).fill('310');
    await page.getByRole('option', { name: '310 Activiteitencommissie' }).click();
    await expect(approve.getByRole('combobox', { name: 'Subkostenplaats' })).toHaveValue('');
    await page.goto('/_fixtures/declaraties');
    await page.getByRole('button', { name: 'Nieuwe declaratie' }).click();
    const form = page.getByRole('dialog');
    await expect(form.getByLabel('Naam rekeninghouder')).toBeVisible();
    await expect(form.getByRole('combobox')).toHaveCount(0);
});

test('the queue decides first, leaves every choice empty and the own declaratie alone', async ({ page }, testInfo) => {
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto('/_fixtures/declaraties/beoordelen');
    await expect(page.getByRole('form')).toHaveCount(0);
    await page.getByRole('button', { name: 'Goedkeuren', exact: true }).click();
    const form = page.getByRole('form', { name: 'Goedkeuren en boeken' });
    await expect(form.getByRole('combobox', { name: 'Rekening' })).toHaveValue('');
    await expect(form.getByRole('combobox', { name: 'Kostenplaats', exact: true })).toHaveValue('');
    await expect(form.getByRole('radio', { name: 'Aankoop voor de vereniging' })).not.toBeChecked();
    await expect(form.getByRole('combobox', { name: 'Btw op de bon' })).toHaveValue('');
    // Boeken with nothing chosen names every field that is still empty.
    await form.getByRole('button', { name: 'Boeken' }).click();
    await expect(form.getByText('Vul dit veld in.')).toHaveCount(4);
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'declaraties-goedkeuren-fout');
    await page.getByRole('button', { name: 'Afwijzen', exact: true }).click();
    await expect(form).toHaveCount(0);
    await expect(page.getByRole('textbox', { name: 'Reden' })).toBeFocused();

    // A declaratie from before the vereniging was btw-plichtig asks no btw.
    await page.getByRole('button', { name: /Prijzen pubquiz/ }).click();
    await page.getByRole('button', { name: 'Goedkeuren', exact: true }).click();
    await expect(form.getByRole('combobox', { name: 'Rekening' })).toBeVisible();
    await expect(form.getByRole('combobox', { name: 'Btw op de bon' })).toHaveCount(0);

    await page.getByRole('button', { name: /Postzegels uitnodigingen/ }).click();
    await expect(page.getByText('Een eigen declaratie keurt een tweede persoon goed.')).toBeVisible();
    await expect(page.getByRole('button', { name: 'Goedkeuren', exact: true })).toHaveCount(0);
});

test('only the penningmeester manages the kostenplaatsen', async ({ page }) => {
    await page.goto('/_fixtures/instellingen/kostenplaatsen');
    await expect(page.getByRole('button', { name: 'Kostenplaats toevoegen', exact: true })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Subkostenplaats toevoegen' })).toBeVisible();
    await page.goto('/_fixtures/instellingen/kostenplaatsen?role=bestuur');
    await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Kostenplaats toevoegen', exact: true })).toHaveCount(0);
    await expect(page.getByRole('button', { name: 'Subkostenplaats toevoegen' })).toHaveCount(0);
    await expect(page.getByRole('button', { name: /^Acties voor/ })).toHaveCount(0);
    await expect(page.getByRole('row', { name: /Reiscommissie/ }).first()).toContainText('Commissie');
});

test('the kostenplaatsen list their numbers as text and change them through the row menu', async ({ page }) => {
    await page.goto('/_fixtures/instellingen/kostenplaatsen');
    await expect(page.getByRole('textbox', { name: /^Nummer/ })).toHaveCount(0);
    const borrel = page.getByRole('row', { name: /Borrel/ }).first();
    await expect(borrel).toContainText('210');
    const menu = page.getByRole('button', { name: 'Acties voor Borrel', exact: true });
    await menu.focus();
    await page.keyboard.press('Enter');
    await expect(page.getByRole('menuitem', { name: 'Hernoemen' })).toBeFocused();
    await page.keyboard.press('ArrowDown');
    await expect(page.getByRole('menuitem', { name: 'Nummer wijzigen' })).toBeFocused();
    await expect(page.getByRole('menuitem', { name: 'Deactiveren' })).toBeVisible();
    await expect(page.getByRole('menuitem', { name: /^Verwijderen/ })).toHaveAttribute('aria-disabled', 'true');
    await page.keyboard.press('Enter');
    const dialog = page.getByRole('dialog', { name: 'Nummer van Borrel wijzigen' });
    await expect(dialog.getByLabel('Nummer')).toHaveValue('210');
    await page.keyboard.press('Escape');
    await expect(menu).toBeFocused();
    await page.keyboard.press('Space');
    await expect(page.getByRole('menu')).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(page.getByRole('menu')).toHaveCount(0);
    await expect(menu).toBeFocused();
    await page.getByRole('button', { name: 'Acties voor Algemeen' }).click();
    await expect(page.getByRole('menuitem', { name: 'Deactiveren' })).toHaveAttribute('aria-disabled', 'true');
    await page.keyboard.press('Escape');
    await expect(page.getByRole('menu')).toHaveCount(0);
    await page.getByRole('group', { name: 'Tonen' }).getByRole('button', { name: 'Inactief' }).click();
    await expect(page.getByRole('rowheader', { name: /Lustrumcommissie/ })).toContainText('Inactief');
    await expect(page.getByRole('rowheader', { name: /Kerstdiner/ })).toBeVisible();
    await expect(page.getByRole('rowheader', { name: /Borrel/ })).toHaveCount(0);
});

test('a new kostenplaats gets the next free number of its group', async ({ page }) => {
    await page.goto('/_fixtures/instellingen/kostenplaatsen');
    await page.getByRole('button', { name: 'Kostenplaats toevoegen', exact: true }).click();
    const dialog = page.getByRole('dialog', { name: 'Kostenplaats toevoegen' });
    await expect(dialog.getByLabel('Nummer')).toHaveValue('120');
    await dialog.getByRole('combobox', { name: 'Groep' }).click();
    await page.getByRole('option', { name: '300 Commissies' }).click();
    await expect(dialog.getByLabel('Nummer')).toHaveValue('350');
    await page.keyboard.press('Escape');
    await page.getByRole('button', { name: 'Subkostenplaats toevoegen' }).click();
    await expect(page.getByRole('dialog', { name: 'Subkostenplaats toevoegen' }).getByLabel('Nummer')).toHaveCount(0);
});

test('the btw report reads like the aangifte and opens the lines behind a figure', async ({ page }) => {
    await page.goto('/_fixtures/rapporten/btw');
    for (const section of [
        'Leveringen en/of diensten binnenland',
        'Verleggingsregelingen: BTW naar u verlegd',
        'Voorbelasting en eindtotaal',
    ]) {
        await expect(page.getByRole('columnheader', { name: section })).toBeVisible();
    }
    await expect(page.getByRole('row', { name: /^1c / })).toContainText('0');
    await expect(page.getByText('OpenCash toont alleen de cijfers en dient niets in.')).toBeVisible();
    // The aangifte takes the voorbelasting in whole euros, rounded up in the vereniging's favour.
    await clickThrough(page.getByRole('link', { name: /^€ 125 exact € 124,50 ?, Regels van rubriek 5b openen$/ }));
    await expect(page.getByRole('heading', { name: 'Regels van rubriek 5b' })).toBeVisible();
    await expect(page.getByRole('table', { name: 'Regels van rubriek 5b' }).getByRole('row')).toHaveCount(4);
    await page.goto('/_fixtures/rapporten/btw?tijdvak=2026-10-01');
    await expect(page.getByRole('combobox', { name: 'Tijdvak' })).toContainText('1 okt 2026 – 31 dec 2026');
    await expect(page.getByRole('link', { name: /Regels van rubriek/ })).toHaveCount(0);
});

test('the aspirant-penningmeester sees what the penningmeester sees and changes nothing', async ({ page }) => {
    await page.goto('/_fixtures/te-verwerken?role=aspirant');
    await expect(page.getByText('Alleen lezen')).toBeVisible();
    await expect(page.getByText('Alleen lezen')).toHaveAccessibleDescription(
        'Je leest mee als aspirant-penningmeester en wijzigt niets.',
    );
    await expect(page.getByRole('link', { name: /Beoordelen/ })).toBeVisible();
    await expect(page.getByRole('link', { name: /Concepten/ })).toHaveCount(0);
    await expect(page.getByRole('button', { name: 'Afschrift uploaden' })).toHaveCount(0);
    await expect(page.getByRole('button', { name: /boeken$/ })).toHaveCount(0);
    await page.goto('/_fixtures/declaraties/beoordelen?role=aspirant');
    await expect(page.getByRole('button', { name: 'Goedkeuren' })).toHaveCount(0);
    await page.goto('/_fixtures/boekingen?role=aspirant');
    await expect(page.getByRole('link', { name: 'Nieuwe boeking' })).toHaveCount(0);
    await page.goto('/_fixtures/instellingen/gebruikers?role=aspirant');
    await expect(page.getByRole('button', { name: 'Uitnodigen' })).toHaveCount(0);
    await expect(page.getByRole('switch').first()).toBeDisabled();
    await expect(page.getByRole('row', { name: /Noa de Aspirant/ })).toContainText('Aspirant-penningmeester');
});

test('a booking line on an asset account becomes a fixed asset with its cost and date', async ({ page }) => {
    await page.goto('/_fixtures/boekingen/2026-0026');
    await page.getByRole('button', { name: 'Activum maken van regel 0100 Inventaris' }).click();
    const dialog = page.getByRole('dialog', { name: 'Activum maken' });
    await expect(dialog).toContainText('Aanschafprijs € 1.200,00 op 5 okt 2026');
    await expect(dialog.getByRole('textbox', { name: 'Naam' })).toHaveValue('Geluidsinstallatie');
    // A line on a balance account has no kostenplaats, so the dialog asks one instead of guessing.
    await expect(dialog.getByRole('combobox', { name: 'Kostenplaats' })).toHaveValue('');
    // The btw comes from the entry's own voorbelasting.
    await expect(dialog.getByRole('textbox', { name: 'Btw op de aankoop' })).toHaveValue('252,00');
    await expect(dialog.getByLabel('Restwaarde')).toHaveValue('0,00');
    await expect(dialog).toContainText('Afschrijving: Lineair');
    await page.goto('/_fixtures/boekingen/2026-0026?role=kascommissie');
    await expect(page.getByRole('button', { name: /Activum maken/ })).toHaveCount(0);
});

test('the fixed asset register meets the balance and the server computes a disposal', async ({ page }) => {
    await page.goto('/_fixtures/vaste-activa');
    await expect(page.getByRole('button', { name: /^Actief toevoegen/ })).toHaveCount(0);
    await expect(page.getByRole('listitem').filter({ hasText: 'Saldo 0100 Inventaris' })).toContainText(
        'Sluit aan op de balans',
    );
    const waiting = page.getByRole('listitem').filter({ hasText: '2026-0026' });
    await expect(waiting.getByRole('link', { name: 'Geluidsinstallatie' })).toBeVisible();
    await expect(waiting.getByRole('button', { name: 'Activum maken van regel Geluidsinstallatie' })).toBeVisible();
    await expect(
        page.getByRole('listitem').filter({ hasText: '2026-0027' }).getByRole('link', { name: 'Naar kosten' }),
    ).toBeVisible();
    const trigger = page.getByRole('button', { name: 'Acties voor Tap-installatie' });
    await trigger.click();
    await page.getByRole('menuitem', { name: 'Afvoeren of verkopen' }).click();
    // The date picker's calendar is a dialog of its own, so the disposal dialog goes by its name.
    const dialog = page.getByRole('dialog', { name: /^Tap-installatie afvoeren/ });
    await dialog.getByRole('button', { name: 'Datum', exact: true }).click();
    await page.locator('[data-day$="-15"] button').click();
    await clickThrough(dialog.getByRole('button', { name: 'Verschil berekenen' }));
    await expect(dialog.getByRole('status')).toHaveText('Boekverlies € 1.080,00');
    await dialog.getByLabel('Opbrengst').fill('1500');
    await clickThrough(dialog.getByRole('button', { name: 'Verschil berekenen' }));
    await expect(dialog.getByRole('status')).toHaveText('Boekwinst € 420,00');
    await page.keyboard.press('Escape');
    await expect(trigger).toBeFocused();
    await page.goto('/_fixtures/vaste-activa?role=kascommissie');
    await expect(page.getByRole('button', { name: /^Acties voor/ })).toHaveCount(0);
});

// The movement of the vaste activa (BW 2:368) and of the eigen vermogen are in the jaarstukken this
// page downloads; tests/it/assets.rs and tests/it/jaarstukken.rs check their figures.
test('the year end proposes the resultaatbestemming beside the download of the jaarstukken', async ({ page }) => {
    await page.goto('/_fixtures/jaarafsluiting');
    await expect(page.getByRole('heading', { name: 'Jaarstukken' })).toBeVisible();
    await expect(page.getByLabel('Toevoeging aan 0510 Bestemmingsreserve lustrum')).toHaveValue('2.500,00');
    await expect(page.getByLabel('Onttrekking aan 0520 Reserve nieuwe tap')).toHaveValue('2.500,00');
    await expect(page.getByText('Rest naar 0500 Algemene reserve')).toBeVisible();
    await expect(page.getByRole('button', { name: 'Resultaatbestemming boeken' })).toBeVisible();
    await page.goto('/_fixtures/jaarafsluiting?role=kascommissie');
    await expect(
        page.getByRole('listitem').filter({ hasText: 'Onttrekking aan 0520 Reserve nieuwe tap' }),
    ).toContainText('€ 2.500,00');
    await expect(page.getByRole('button', { name: /boeken$/ })).toHaveCount(0);
});

test('the reserves show their ALV decision, their movement and a herbestemming', async ({ page }) => {
    await page.goto('/_fixtures/rapporten/reserves');
    await page.getByRole('button', { name: 'Verloop Reserve nieuwe tap' }).click();
    const tap = page.getByRole('table', { name: 'Verloop Reserve nieuwe tap' });
    await expect(tap.getByRole('row', { name: /2025-2026/ })).toContainText('-€ 2.500,00');
    await expect(page.getByText('Niet gebruikt sinds 2021')).toBeVisible();
    await expect(page.getByText('Onder de ondergrens van € 6.000,00')).toBeVisible();
    await expect(page.getByText(/Besloten door ALV op 12 mrt 2024/)).toBeVisible();
    const moves = page.getByRole('table', { name: 'Vrijval en herbestemmingen' });
    await expect(moves.getByRole('row', { name: /Reserve nieuwe tap/ })).toContainText('Bestemmingsreserve lustrum');
    await expect(moves.getByRole('row', { name: /Reserve nieuwe tap/ })).toContainText('€ 2.500,00');
    await page.getByRole('button', { name: 'Verloop Bestemmingsreserve lustrum' }).click();
    const lustrum = page.getByRole('table', { name: 'Verloop Bestemmingsreserve lustrum' });
    await expect(lustrum.getByRole('row', { name: /2025-2026/ })).toContainText('+€ 2.500,00');
    await page.getByRole('button', { name: 'Acties voor Algemene reserve' }).click();
    await expect(page.getByRole('menu')).toBeVisible();
    await expect(page.getByRole('menuitem', { name: 'Vrijval of herbestemming' })).toHaveCount(0);
    await page.keyboard.press('Escape');
    await expect(page.getByRole('menu')).toHaveCount(0);
    await page.getByRole('button', { name: 'Acties voor Reserve nieuwe tap' }).click();
    await expect(page.getByRole('menuitem', { name: 'Vrijval of herbestemming' })).toHaveAttribute(
        'aria-disabled',
        'true',
    );
    await page.keyboard.press('Escape');
    await expect(page.getByRole('menu')).toHaveCount(0);
    const trigger = page.getByRole('button', { name: 'Acties voor Reserve jubileumboek' });
    await trigger.click();
    await page.getByRole('menuitem', { name: 'Vrijval of herbestemming' }).click();
    const dialog = page.getByRole('dialog', { name: 'Vrijval of herbestemming Reserve jubileumboek' });
    await expect(dialog).toContainText('€ 500,00 gaat op de besluitdatum over. Het resultaat verandert niet.');
    await dialog.getByRole('combobox', { name: 'Naar' }).click();
    await page.getByRole('option', { name: 'Nieuwe bestemmingsreserve…' }).click();
    await expect(dialog.getByLabel('Nummer')).toBeVisible();
    await expect(dialog.getByLabel('Naam')).toBeVisible();
    await expect(dialog.getByRole('radio', { name: 'ALV' })).toBeChecked();
    await expect(dialog.getByLabel('Reden')).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(trigger).toBeFocused();
    await page.goto('/_fixtures/rapporten/reserves?role=kascommissie');
    await expect(page.getByRole('button', { name: /^Acties voor/ })).toHaveCount(0);
});

test('the budget report groups the kostenplaatsen and compares the budget versions', async ({ page }) => {
    await page.goto('/_fixtures/rapporten/kostenplaatsen');
    const table = page.getByRole('table', { name: 'Begroting 2026-2027' });
    for (const header of ['Begroting', 'Realisatie', 'Verschil t.o.v. begroting']) {
        await expect(table.getByRole('columnheader', { name: header, exact: true })).toBeVisible();
    }
    await expect(table.getByRole('row').nth(2)).toContainText('Totaal');
    for (const group of ['100 Algemeen', '200 Overige activiteiten', '300 Commissies', '400 Vaste lasten']) {
        await expect(table.getByRole('columnheader', { name: group })).toBeVisible();
    }
    await expect(table.getByRole('columnheader', { name: '900 Buitengewoon' })).toHaveCount(0);
    await expect(table.getByRole('row').last()).toHaveAccessibleName(/^Onvoorzien/);
    await expect(table.getByRole('row', { name: /Onvoorzien/ })).toContainText('€ 500,00');
    await expect(table.getByRole('row', { name: /340 Almanakcommissie/ })).toContainText('+€ 120,00');
    // The warning is an icon whose text shows in a tooltip.
    const over = table
        .getByRole('row', { name: /310 Activiteitencommissie/ })
        .getByRole('button', { name: 'Over budget' });
    await over.hover();
    await expect(page.locator('[data-slot=tooltip-content]')).toHaveText('Over budget');
    await expect(table.getByRole('row', { name: /310 Activiteitencommissie/ })).toContainText('212,40');
    await expect(page.getByRole('table', { name: 'Reserveringen' })).toContainText(
        'Toevoeging aan Bestemmingsreserve lustrum',
    );
    await page.goto('/_fixtures/rapporten/kostenplaatsen?versie=vergelijken');
    await expect(page.getByRole('combobox', { name: 'Versie' })).toContainText('Begroting naast herbegroting');
    await expect(table.getByRole('columnheader', { name: 'Herbegroting (H-ALV)' })).toBeVisible();
    await expect(table.getByRole('columnheader', { name: 'Begroting', exact: true })).toBeVisible();
    await page.getByRole('button', { name: 'Exporteren' }).click();
    for (const format of ['Excel', 'CSV', 'PDF']) {
        await expect(page.getByRole('menuitem', { name: format })).toBeVisible();
    }
});

test('the staat van baten en lasten has no budget per account', async ({ page }) => {
    await page.goto('/_fixtures/rapporten/resultaat');
    await expect(page.getByRole('columnheader', { name: 'Begroot' })).toHaveCount(0);
    await expect(page.getByRole('columnheader', { name: '2025-2026' }).first()).toBeVisible();
});

test('the penningmeester edits the voorlopige budget version on its own page', async ({ page }) => {
    await page.goto('/_fixtures/instellingen/begroting');
    await expect(page.getByRole('combobox', { name: 'Versie' })).toContainText('Herbegroting (voorlopig)');
    await expect(page.getByLabel('Begrote baten Borrel')).toHaveValue('240,00');
    await expect(page.getByLabel('Begrote lasten Borrel')).toHaveValue('560,00');
    await expect(page.getByLabel('Begrote baten Algemeen')).toHaveValue('14.500,00');
    const input = page.getByLabel('Begrote baten Algemeen');
    expect(await input.evaluate((element: HTMLInputElement) => element.scrollWidth <= element.clientWidth)).toBe(true);
    await expect(page.getByRole('row', { name: /Borrel/ }).first()).toContainText('320,00');
    await expect(page.getByLabel('Begrote lasten Onvoorzien')).toHaveValue('300,00');
    // A new version starts once the ALV adopted the latest one.
    await page.goto('/_fixtures/instellingen/begroting?state=vastgesteld');
    await expect(page.getByText('Vastgesteld door de ALV op 11 feb 2027')).toBeVisible();
    await page.getByRole('button', { name: 'Nieuwe versie' }).click();
    await expect(page.getByRole('dialog', { name: 'Nieuwe versie' })).toContainText('Begint als kopie');
    await page.keyboard.press('Escape');
    // An earlier version shows its own figures and no longer changes; begroting.spec.ts picks it
    // in the version select on a seeded vereniging.
    await page.goto('/_fixtures/instellingen/begroting?versie=1');
    await expect(page.getByRole('combobox', { name: 'Versie' })).toContainText('Begroting');
    await expect(page.getByLabel('Begrote baten Borrel')).toHaveCount(0);
    await expect(page.getByRole('row', { name: /Borrel/ }).first()).toContainText('€ 200,00');
    await page.goto('/_fixtures/instellingen/begroting?role=bestuur');
    await expect(page.getByLabel('Begrote baten Borrel')).toHaveCount(0);
    await page.goto('/_fixtures/instellingen/kostenplaatsen');
    await expect(page.getByLabel('Naam groep 900 – 999')).toHaveValue('Buitengewoon');
    await page.goto('/_fixtures/instellingen/kostenplaatsen?role=bestuur');
    await expect(page.getByRole('row', { name: /400 – 499/ })).toContainText('Vaste lasten');
});

test('an asset from the beginbalans asks its cost, purchase date and depreciation so far', async ({ page }) => {
    await page.goto('/_fixtures/beginbalans');
    await page.getByRole('button', { name: 'Activum maken van regel 0100 Inventaris' }).click();
    const dialog = page.getByRole('dialog', { name: 'Activum maken' });
    await expect(dialog).toContainText('Boekwaarde € 1.500,00 op 1 sep 2026, uit de beginbalans.');
    await expect(dialog.getByLabel('Aanschafprijs')).toBeVisible();
    await expect(dialog.getByLabel('Afgeschreven tot nu')).toBeVisible();
    await expect(dialog.getByRole('button', { name: /Aanschaf/ })).toBeVisible();
});

for (const [path, row, name] of [
    ['/_fixtures/boekingen/concepten', /^Acties voor/, 'Verwijderen'],
    ['/_fixtures/boekingen/terugkerend', /^Acties voor/, 'Stoppen'],
    ['/_fixtures/boekingen/nieuw', null, /^Regel \d+ verwijderen$/],
    ['/_fixtures/instellingen/kostenplaatsen', 'Acties voor Kerstdiner', 'Verwijderen'],
    ['/_fixtures/account/passkeys', /^Acties voor/, 'Verwijderen'],
    ['/_fixtures/account/sessies', null, 'Andere sessies beëindigen'],
    ['/_fixtures/instellingen/export', null, 'Opzeggen'],
    ['/_fixtures/vaste-activa', /^Acties voor/, 'Verwijderen'],
] as const) {
    test(`the delete action on ${path} turns solid danger on hover`, async ({ page }) => {
        await page.goto(path);
        if (path.endsWith('/nieuw')) {
            await page.getByRole('button', { name: 'Regel toevoegen' }).first().click();
        }
        const danger = await page.evaluate(() => {
            const probe = document.createElement('div');
            probe.style.background = 'var(--oc-danger)';
            probe.style.color = 'var(--oc-on-danger)';
            document.body.append(probe);
            const style = getComputedStyle(probe);
            const colours = { background: style.backgroundColor, text: style.color };
            probe.remove();
            return colours;
        });
        if (row) {
            await page.getByRole('button', { name: row }).first().click();
        }
        const action = row ? page.getByRole('menuitem', { name }) : page.getByRole('button', { name }).first();
        await action.hover();
        await expect(action).toHaveCSS('background-color', danger.background);
        await expect(action).toHaveCSS('color', danger.text);
    });
}

for (const width of [1280, 375]) {
    test(`the top bar stays put and only main scrolls, by keyboard too, at ${width} px`, async ({ page }) => {
        await page.setViewportSize({ width, height: 600 });
        await page.goto('/_fixtures/rapporten/saldibalans');
        await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
        await page.keyboard.press('Tab');
        await expect(page.getByRole('link', { name: 'Naar de inhoud' })).toBeFocused();
        await page.keyboard.press('Enter');
        await expect(page.getByRole('main')).toBeFocused();
        await page.keyboard.press('End');
        const main = page.getByRole('main');
        await expect.poll(() => main.evaluate((element) => element.scrollTop)).toBeGreaterThan(0);
        expect(await page.evaluate(() => document.scrollingElement?.scrollTop ?? 0)).toBe(0);
        const header = await page.locator('header').first().boundingBox();
        expect(header?.y).toBe(0);
        await expect(page.locator('header').getByRole('button', { name: 'Menu in- of uitklappen' })).toBeInViewport();
    });
}

for (const width of [1280, 375]) {
    test(`the title and its action share one line at ${width} px`, async ({ page }) => {
        await page.setViewportSize({ width, height: 800 });
        for (const [path, action] of [
            ['/_fixtures/boekingen', 'Nieuwe boeking'],
            ['/_fixtures/declaraties', 'Nieuwe declaratie'],
            ['/_fixtures/rapporten/balans', 'Exporteren'],
        ] as const) {
            await page.goto(path);
            const title = await page.getByRole('heading', { level: 1 }).boundingBox();
            const button = await page
                .getByRole(path.endsWith('balans') ? 'button' : 'link', { name: action })
                .or(page.getByRole('button', { name: action }))
                .first()
                .boundingBox();
            const bar = await page.locator('header').first().boundingBox();
            expect(title && button && bar).toBeTruthy();
            if (!title || !button || !bar) continue;
            expect(button.y).toBeGreaterThan(bar.y + bar.height);
            if (width === 1280) {
                expect(Math.abs(title.y + title.height / 2 - (button.y + button.height / 2))).toBeLessThan(4);
                expect(button.x).toBeGreaterThan(title.x + title.width);
            } else {
                expect(button.y + button.height).toBeGreaterThan(title.y);
            }
        }
    });
}

test('the boekjaar sits once at the right of the top bar, and no page repeats it as a filter', async ({ page }) => {
    for (const path of [
        '/_fixtures/rekening?nummer=1100',
        '/_fixtures/rapporten/balans',
        '/_fixtures/rapporten/kostenplaatsen',
    ]) {
        await page.goto(path);
        await expect(page.getByRole('combobox', { name: 'Boekjaar' })).toHaveCount(0);
        const bar = await page.locator('header').boundingBox();
        const menu = await page.locator('header').getByRole('button', { name: 'Boekjaar 2026-2027' }).boundingBox();
        expect(bar && menu && menu.x + menu.width > bar.x + bar.width - 80).toBe(true);
    }
});

test('a negative amount puts the sign before the euro sign', async ({ page }) => {
    await page.goto('/_fixtures/rapporten/kostenplaatsen');
    await expect(page.getByText(/€\s-/)).toHaveCount(0);
    await expect(page.getByText(/-€\s\d/).first()).toBeVisible();
});

test('the lists show a kostenplaats with its number', async ({ page }) => {
    await page.goto('/_fixtures/boekingen');
    await expect(page.getByRole('row', { name: /2026-0114/ })).toContainText('320 Reiscommissie');
    await page.goto('/_fixtures/home');
    await expect(page.getByRole('table', { name: 'Laatste boekingen' })).toContainText('340 Almanakcommissie');
});

test('a suspended vereniging sees the reason and the way to its export', async ({ page }) => {
    await page.goto('/_fixtures/home?banner=suspended');
    const banner = page
        .getByRole('main')
        .getByText('OpenCash heeft jullie administratie beperkt tot lezen en exporteren.', {
            exact: false,
        });
    await expect(banner).toBeVisible();
    await expect(
        page.getByText('Reden: Er ging spam via OpenCash uit naar adressen buiten de vereniging.'),
    ).toBeVisible();
    await expect(page.getByRole('main').getByRole('link', { name: 'Naar export' })).toHaveAttribute(
        'href',
        '/settings/export',
    );
});

test('the bank consent for Ponto shows its end and the button that renews it', async ({ page }) => {
    await page.goto('/_fixtures/instellingen/rekeningen?banner=ponto');
    await expect(page.getByText('Toestemming van de bank loopt af')).toBeVisible();
    await expect(page.getByRole('button', { name: 'Toestemming vernieuwen' })).toBeVisible();
    await page.goto('/_fixtures/instellingen/rekeningen?banner=ponto-verlopen');
    await expect(page.getByText('Inlezen via Ponto gestopt')).toBeVisible();
    await expect(page.getByRole('button', { name: 'Toestemming vernieuwen' })).toBeVisible();
    await page.goto('/_fixtures/instellingen/rekeningen');
    await expect(page.getByRole('button', { name: 'Toestemming vernieuwen' })).toHaveCount(0);
    await page.goto('/_fixtures/instellingen/ponto?state=bijna');
    await expect(page.getByText('Toestemming van de bank loopt af')).toBeVisible();
    await page.goto('/_fixtures/instellingen/ponto');
    await expect(page.getByText('Toestemming van de bank loopt af')).toHaveCount(0);
});

test('a stopped read through Ponto shows why on Bankrekeningen, Te verwerken and the Ponto page', async ({ page }) => {
    await page.goto('/_fixtures/instellingen/rekeningen?banner=ponto-geblokkeerd');
    await expect(page.getByText('Ponto heeft jullie organisatie geblokkeerd')).toBeVisible();
    await expect(page.getByRole('button', { name: 'Toestemming vernieuwen' })).toHaveCount(0);
    await page.goto('/_fixtures/te-verwerken?banner=ponto-onbereikbaar');
    await expect(page.getByText('Ponto is niet bereikbaar')).toBeVisible();
    await page.goto('/_fixtures/te-verwerken?banner=ponto-verlopen');
    await expect(page.getByRole('button', { name: 'Toestemming vernieuwen' })).toBeVisible();
    await page.goto('/_fixtures/instellingen/ponto?state=geblokkeerd');
    await expect(page.getByText('Ponto heeft jullie organisatie geblokkeerd')).toBeVisible();
    await expect(page.getByText(/Laatst ingelezen/)).toHaveCount(1);
    await page.goto('/_fixtures/instellingen/rekeningen?banner=ponto-weg');
    await expect(page.getByText('Niet meer via Ponto')).toBeVisible();
    // A line in another currency waits with its own amount, and the penningmeester books it in euro.
    await page.goto('/_fixtures/te-verwerken?state=valuta');
    await expect(page.getByRole('heading', { name: 'In een andere valuta' })).toBeVisible();
    await expect(page.getByText(/149,5/)).toBeVisible();
    await page.getByRole('button', { name: 'Boeken: Synthetic Print Ltd' }).click();
    await expect(page.getByLabel('Bedrag in euro')).toBeVisible();
});

test('the Congressus invoices wait as proposals to book, write off or skip', async ({ page }) => {
    await page.goto('/_fixtures/te-verwerken');
    const invoices = page.getByRole('table', { name: 'Congressus-facturen te verwerken' });
    await expect(invoices.getByRole('row')).toHaveCount(6);
    await expect(
        page.getByText(/Debiteuren in het grootboek: €\s132,10\. Open in Congressus: €\s102,10\./),
    ).toBeVisible();
    await expect(
        invoices.getByText('De regels tellen niet op tot het bedrag inclusief of exclusief btw.'),
    ).toBeVisible();
    await expect(page.getByRole('button', { name: 'Boeken: 2026-0431' })).toHaveCount(0);
    await expect(invoices.getByText('Creditfactuur')).toBeVisible();
    await page.getByRole('checkbox', { name: '2026-0412 selecteren' }).click();
    await page.getByRole('checkbox', { name: '2026-0420 selecteren' }).click();
    await expect(page.getByRole('button', { name: '2 overslaan' })).toBeVisible();
    await expect(page.getByRole('checkbox', { name: '2026-0207 selecteren' })).toHaveCount(0);
    await page.getByRole('button', { name: 'Boeken: 2026-0418' }).click();
    const dialog = page.getByRole('dialog', { name: 'Boeken: 2026-0418' });
    await expect(dialog.getByText('Btw 21%')).toBeVisible();
    await expect(dialog.getByRole('combobox', { name: 'Opbrengst 21%' })).toHaveValue('');
    await expect(dialog.getByRole('checkbox', { name: 'Onthouden' })).not.toBeChecked();
    await page.keyboard.press('Escape');
    await page.getByRole('button', { name: 'Afboeken: 2026-0207' }).click();
    await expect(page.getByRole('dialog', { name: 'Afboeken: 2026-0207' })).toContainText(
        /€\s45,00 op Oninbare contributie, vandaag\./,
    );
});

test('a bank line that collects or returns Congressus invoices is booked with one click only without a difference', async ({
    page,
}) => {
    await page.goto('/_fixtures/te-verwerken');
    const lines = page.getByRole('table', { name: 'Bankregels te verwerken' });
    const batch = lines.getByRole('row', { name: /SEPA incasso batch/ });
    await expect(batch).toContainText('Incasso Congressus: 2026-0412, 2026-0418');
    await expect(batch.getByRole('button', { name: 'Boeken als incasso: Studievereniging Voorbeeld' })).toBeVisible();
    const storno = lines.getByRole('row', { name: /Storno 2026-0412/ });
    await expect(storno).toContainText('Storno Congressus: 2026-0412, weer open');
    await expect(storno).toContainText(/Verschil -€\s5,00 met de facturen/);
    await expect(storno.getByRole('button', { name: /^Boeken als storno/ })).toHaveCount(0);
    await expect(storno.getByRole('button', { name: 'Verwerken: J. Bakker' })).toBeVisible();
});

test('a bank account card shows only its lines, and a second click every line', async ({ page }) => {
    await page.goto('/_fixtures/te-verwerken');
    const lines = page.getByRole('table', { name: 'Bankregels te verwerken' });
    await expect(lines.getByRole('row')).toHaveCount(8);
    await expect(lines.getByText('Bank', { exact: true }).first()).toBeVisible();
    const almanak = page.getByRole('link', { name: /Bank Almanakcommissie/ });
    await clickThrough(almanak);
    await expect(page).toHaveURL(/\?rekening=2$/);
    await expect(almanak).toHaveAttribute('aria-current', 'true');
    await expect(page.getByText('Niets te verwerken.')).toBeVisible();
    await expectNoAxeViolations(page);
    await clickThrough(page.getByRole('link', { name: /Bank NL05/ }));
    await expect(page).toHaveURL(/\?rekening=1$/);
    await expect(lines.getByRole('row')).toHaveCount(8);
    await expect(lines.getByText('Bank', { exact: true })).toHaveCount(0);
    await expectNoAxeViolations(page);
    await clickThrough(page.getByRole('link', { name: 'Alle rekeningen' }));
    await expect(page).toHaveURL(/\/_fixtures\/te-verwerken$/);
    await expect(page.getByRole('link', { name: /Bank Almanakcommissie/ })).not.toHaveAttribute('aria-current');
});

test('a rejected vereniging sees the reason and the way to its export', async ({ page }) => {
    await page.goto('/_fixtures/home?banner=rejected');
    await expect(page.getByRole('main').getByText('Jullie aanmelding is afgewezen.', { exact: false })).toBeVisible();
    await expect(page.getByText('Reden: Geen vereniging')).toBeVisible();
    await expect(page.getByRole('main').getByRole('link', { name: 'Naar export' })).toHaveAttribute(
        'href',
        '/settings/export',
    );
});

test('a rejected vereniging whose bezwaar runs sees the day it came in and no last day', async ({ page }) => {
    await page.goto('/_fixtures/home?banner=objection');
    const alert = page.getByRole('main').locator('[data-slot=alert]').first();
    await expect(alert).toContainText(
        'Jullie bezwaar is ontvangen op 20 okt 2026. Tot de beslissing verwijdert OpenCash niets.',
    );
    await expect(alert).not.toContainText('Alleen lezen tot');
    await expect(alert.getByText('Reden: Geen vereniging')).toBeVisible();
    await expect(alert.getByRole('link', { name: 'Naar export' })).toHaveAttribute('href', '/settings/export');
    await expectNoAxeViolations(page);
});

test('the penningmeester answers the team question from the banner', async ({ page }) => {
    await page.goto('/_fixtures/home?banner=question');
    await expect(page.getByText('Vraag van het OpenCash-team:')).toBeVisible();
    await page.getByRole('main').getByRole('button', { name: 'Beantwoorden' }).click();
    const dialog = page.getByRole('dialog', { name: 'Vraag beantwoorden' });
    await expect(dialog.getByRole('textbox', { name: 'Antwoord' })).toBeVisible();
    await expectNoAxeViolations(page);
});

test('an answered question says the answer is sent and offers no second answer', async ({ page }) => {
    await page.goto('/_fixtures/home?banner=answered');
    await expect(page.getByRole('status').filter({ hasText: 'Jullie antwoord is verstuurd.' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Beantwoorden' })).toHaveCount(0);
});

/** Fails when the boxes of `a` and `b` share any area. */
async function expectApart(a: Locator, b: Locator) {
    // Text drawn in the fallback font wraps onto more lines than in Plus Jakarta Sans.
    await a.page().evaluate(() => document.fonts.ready);
    const [one, two] = [await a.boundingBox(), await b.boundingBox()];
    expect(one && two).toBeTruthy();
    if (!one || !two) {
        return;
    }
    const apart =
        one.x + one.width <= two.x ||
        two.x + two.width <= one.x ||
        one.y + one.height <= two.y ||
        two.y + two.height <= one.y;
    expect(apart, `${JSON.stringify(one)} overlaps ${JSON.stringify(two)}`).toBe(true);
}

// NOTE: WCAG 2.2 SC 1.4.10 Reflow: at 320 CSS px nothing may cover other content.
for (const width of [320, 390]) {
    test(`the admin badge stays clear of the page title at ${width} px`, async ({ page }, testInfo) => {
        await page.setViewportSize({ width, height: 844 });
        await page.goto('/_fixtures/beheer/vereniging');
        const main = page.getByRole('main');
        await expectApart(
            main.getByRole('navigation', { name: 'Kruimelpad' }).locator('[data-slot=breadcrumb-page]'),
            main.getByText('Alleen metadata', { exact: true }),
        );
        await screenshot(page, testInfo, `beheer-vereniging-${width}`);
    });

    for (const banner of ['pending', 'readonly', 'suspended', 'leaving', 'rejected', 'objection']) {
        test(`the ${banner} banner's link stays clear of its text at ${width} px`, async ({ page }, testInfo) => {
            await page.setViewportSize({ width, height: 844 });
            await page.goto(`/_fixtures/home?banner=${banner}`);
            const alert = page.locator('[data-slot=alert]').first();
            await expectApart(alert.locator('[data-slot=alert-description]'), alert.getByRole('link'));
            await screenshot(page, testInfo, `banner-${banner}-${width}`);
        });
    }
}

for (const width of [320, 390]) {
    test(`the Congressus buttons stay inside their page at ${width} px`, async ({ page }) => {
        await page.setViewportSize({ width, height: 844 });
        await page.goto('/_fixtures/instellingen/congressus');
        const main = page.getByRole('main');
        const outer = await main.boundingBox();
        expect(outer).not.toBeNull();
        for (const name of ['Nu ophalen', 'Vervangen', 'Ontkoppelen']) {
            const box = await main.getByRole('button', { name, exact: true }).boundingBox();
            expect(box).not.toBeNull();
            if (box && outer) {
                expect(box.x).toBeGreaterThanOrEqual(outer.x);
                expect(box.x + box.width).toBeLessThanOrEqual(outer.x + outer.width);
            }
        }
    });
}

// NOTE: WCAG 2.2 SC 4.1.2: a banner's action goes to another page, so it is a link, never a button.
for (const banner of ['pending', 'readonly', 'suspended', 'leaving', 'rejected', 'objection']) {
    test(`the ${banner} banner's action is a link`, async ({ page }) => {
        await page.goto(`/_fixtures/home?banner=${banner}`);
        const alert = page.locator('[data-slot=alert]').first();
        await expect(alert.getByRole('link')).toHaveCount(1);
        await expect(alert.getByRole('button')).toHaveCount(0);
        await expectNoAxeViolations(page);
    });
}
