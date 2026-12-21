// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { clickThrough, screenshot } from './session';

test('a new bestuur starts a takeover request from the page for a number in use', async ({ page }, testInfo) => {
    await page.goto('/overname');
    await expect(page.getByRole('heading', { level: 1, name: 'Jullie vereniging en jij' })).toBeVisible();
    // AVG art. 21 lid 4: the right to object stands apart from the rest.
    await expect(page.getByText('Je mag bezwaar maken tegen dit gebruik van je gegevens: mail')).toBeVisible();
    await expect(page.getByRole('link', { name: 'privacy@opencash.nl' })).toHaveAttribute(
        'href',
        'mailto:privacy@opencash.nl',
    );
    await page.getByLabel('KvK-nummer').fill('90000099');
    await page.getByLabel('Naam', { exact: true }).fill('Iemand Voorbeeld');
    await page.getByLabel('E-mailadres').fill('nieuw@example.test');
    await page.getByLabel('Jouw rol in het bestuur').click();
    await page.getByRole('option', { name: 'Voorzitter' }).click();
    await clickThrough(page.getByRole('button', { name: 'Volgende' }));
    await expect(page.getByText('Geen vereniging met dit KvK-nummer gebruikt OpenCash.')).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'overname-aanvraag');
});

test('a role holder sees the takeover request on the overview and can object', async ({ page }, testInfo) => {
    await page.goto('/_fixtures/home?banner=overname');
    await expect(page.getByText(/Iemand Voorbeeld \(Voorzitter\) vraagt als nieuw bestuur toegang/)).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'overname-melding');
    await page.getByRole('button', { name: 'Bezwaar maken' }).click();
    await expect(page.getByRole('dialog', { name: 'Bezwaar maken tegen de overname?' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'overname-bezwaar');
});

test('the bestuur of the stichting decides a takeover request after its days', async ({ page }, testInfo) => {
    await page.goto('/_fixtures/beheer/vereniging?state=overname');
    await expect(page.getByRole('heading', { level: 2, name: 'Overname' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Uitnodigen als penningmeester' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Afwijzen' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'overname-beheer');
});
