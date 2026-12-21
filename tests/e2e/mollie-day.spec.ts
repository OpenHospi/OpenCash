// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, type Page, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { screenshot } from './session';

/** Opens a day and its booking dialog once the day's panel has opened in full. */
async function openDay(page: Page, day: RegExp) {
    await page.getByRole('button', { name: day }).click();
    const book = page.getByRole('button', { name: /Mollie .* boeken/ });
    // A click on the button while the panel still slides open, clipped, sometimes opens no dialog;
    // the day sits below the bank lines, so the button is scrolled into view until it shows whole.
    await expect(async () => {
        await book.scrollIntoViewIfNeeded();
        await expect(book).toBeInViewport({ ratio: 1, timeout: 500 });
    }).toPass();
    await book.click();
}

test('a Mollie day opens to its payments with the proposed account', async ({ page }, testInfo) => {
    await page.goto('/_fixtures/te-verwerken/mollie');
    await expect(page.getByRole('heading', { name: 'Mollie', exact: true })).toBeVisible();
    await page.getByRole('button', { name: /15 sep 2026/ }).click();
    await expect(page.getByText('Contributie 2026-2027')).toBeVisible();
    await expect(page.getByText('Onthouden', { exact: true })).toBeVisible();
    await expect(page.getByText('Laatste keuze')).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'mollie-dag');
});

test('the penningmeester books a day with Onthouden per payment', async ({ page }, testInfo) => {
    await page.goto('/_fixtures/te-verwerken/mollie');
    await openDay(page, /15 sep 2026/);
    const dialog = page.getByRole('dialog');
    await expect(dialog).toBeVisible();
    await expect(dialog.getByRole('checkbox', { name: 'Onthouden' })).toHaveCount(3);
    await expect(dialog.getByRole('button', { name: 'Bevestigen' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'mollie-dag-boeken');
});

test('a refund of a booked payment keeps its account', async ({ page }) => {
    await page.goto('/_fixtures/te-verwerken/mollie');
    await openDay(page, /16 sep 2026/);
    await expect(page.getByRole('dialog').getByText(/Op de rekening van de betaling: 8100/)).toBeVisible();
    await expect(page.getByRole('dialog').getByRole('checkbox')).toHaveCount(0);
});

test('the aspirant-penningmeester reads the days and books nothing', async ({ page }) => {
    await page.goto('/_fixtures/te-verwerken/mollie?role=aspirant');
    await page.getByRole('button', { name: /15 sep 2026/ }).click();
    await expect(page.getByText('Ticket gala').first()).toBeVisible();
    await expect(page.getByRole('button', { name: /Mollie .* boeken/ })).toHaveCount(0);
});

test('a settlement shows its costs and books them on the proposed account', async ({ page }, testInfo) => {
    await page.goto('/_fixtures/te-verwerken/mollie');
    await expect(page.getByRole('heading', { name: 'Mollie-uitbetalingen' })).toBeVisible();
    await expect(page.getByText(/kosten €\s3,15 · uitbetaald €\s39,75/)).toBeVisible();
    await page.getByRole('button', { name: /Kosten van de uitbetaling van 30 sep 2026 boeken/ }).click();
    const dialog = page.getByRole('dialog');
    await expect(dialog.getByText(/Kosten: €\s3,15/)).toBeVisible();
    await expect(dialog.getByRole('button', { name: 'Kosten boeken' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'mollie-uitbetaling-boeken');
});

test('the aspirant-penningmeester reads a settlement and books nothing', async ({ page }) => {
    await page.goto('/_fixtures/te-verwerken/mollie?role=aspirant');
    await expect(page.getByText('Uitbetaling van 30 sep 2026')).toBeVisible();
    await expect(page.getByRole('button', { name: /Kosten van de uitbetaling/ })).toHaveCount(0);
});

test('an invoice of Mollie deducts its btw on the proposed account', async ({ page }, testInfo) => {
    await page.goto('/_fixtures/te-verwerken/mollie');
    await expect(page.getByRole('heading', { name: 'Mollie-facturen' })).toBeVisible();
    await expect(page.getByText(/Kosten €\s3,15 · btw €\s0,55/)).toBeVisible();
    await page.getByRole('button', { name: 'Btw van factuur 2026.10001 boeken' }).click();
    const dialog = page.getByRole('dialog');
    await expect(dialog.getByText(/Btw: €\s0,55/)).toBeVisible();
    await expect(dialog.getByRole('button', { name: 'Btw aftrekken' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'mollie-factuur-btw');
});

test('a Mollie movement OpenCash does not book waits until it is handled', async ({ page }) => {
    await page.goto('/_fixtures/te-verwerken/mollie');
    await expect(page.getByText('Deze Mollie-bewegingen boekt OpenCash niet. Boek ze zelf.')).toBeVisible();
    await expect(page.getByText('topup')).toBeVisible();
    await expect(page.getByRole('button', { name: 'Afgehandeld' })).toBeVisible();
    await expectNoAxeViolations(page);
});

test('the aspirant-penningmeester reads Mollie invoices and handles nothing', async ({ page }) => {
    await page.goto('/_fixtures/te-verwerken/mollie?role=aspirant');
    await expect(page.getByText('Factuur 2026.10001 van 1 okt 2026')).toBeVisible();
    await expect(page.getByRole('button', { name: /Btw van factuur/ })).toHaveCount(0);
    await expect(page.getByRole('button', { name: 'Afgehandeld' })).toHaveCount(0);
});

test('a bank line paying a Mollie invoice is proposed without btw and btw asks why', async ({ page }, testInfo) => {
    await page.goto('/_fixtures/te-verwerken/mollie');
    await page.getByRole('button', { name: 'Boeken: Mollie B.V.' }).click();
    const book = page.getByRole('dialog');
    const warning = book.getByText('De btw van Mollie-factuur 2026.10001 is al afgetrokken op de factuurdatum.');
    await expect(warning).toHaveCount(0);
    await book.getByRole('combobox', { name: 'Btw' }).click();
    await page.getByRole('option', { name: '21%' }).click();
    await expect(warning).toBeVisible();
    await expect(book.getByLabel('Waarom toch met btw?')).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'mollie-factuur-bank');
});
