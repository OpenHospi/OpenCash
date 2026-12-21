// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { deflateSync } from 'node:zlib';

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { answered, screenshot, signInAsPenningmeester } from './session';

/** Returns the CRC-32 of a PNG chunk's type and data. */
function crc32(bytes: Buffer) {
    let crc = 0xffffffff;
    for (const byte of bytes) {
        crc ^= byte;
        for (let bit = 0; bit < 8; bit++) {
            crc = crc & 1 ? (crc >>> 1) ^ 0xedb88320 : crc >>> 1;
        }
    }
    return (crc ^ 0xffffffff) >>> 0;
}

function chunk(type: string, data: Buffer) {
    const length = Buffer.alloc(4);
    length.writeUInt32BE(data.length);
    const body = Buffer.concat([Buffer.from(type, 'ascii'), data]);
    const crc = Buffer.alloc(4);
    crc.writeUInt32BE(crc32(body));
    return Buffer.concat([length, body, crc]);
}

/** A synthetic 64 by 64 grey PNG. */
function png() {
    const header = Buffer.alloc(13);
    header.writeUInt32BE(64, 0);
    header.writeUInt32BE(64, 4);
    header[8] = 8; // bit depth
    header[9] = 0; // greyscale
    const rows = Buffer.alloc(64 * 65, 0x80);
    for (let row = 0; row < 64; row++) rows[row * 65] = 0; // filter type none
    return Buffer.concat([
        Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
        chunk('IHDR', header),
        chunk('IDAT', deflateSync(rows)),
        chunk('IEND', Buffer.alloc(0)),
    ]);
}

test('the penningmeester uploads a logo under Algemeen that waits for the team and shows in the sidebar', async ({
    page,
}, testInfo) => {
    await signInAsPenningmeester(page, testInfo);
    await page.goto('/settings/vereniging');
    await expect(page.getByRole('heading', { level: 3, name: 'Logo' })).toBeVisible();
    await expect(page.getByText('Nog geen logo.')).toBeAttached();
    await expectNoAxeViolations(page);

    // A chosen file uploads at once.
    const field = page.getByLabel('Kies een PNG, JPEG of WebP van hoogstens 2 MB');
    const uploaded = answered(page);
    await field.setInputFiles({ name: 'logo.svg', mimeType: 'image/svg+xml', buffer: Buffer.from('<svg/>') });
    await uploaded;
    await expect(page.getByText('Kies een PNG, JPEG of WebP. Een SVG neemt OpenCash niet aan.')).toBeVisible();
    await expect(field).toHaveAttribute('aria-invalid', 'true');
    await expectNoAxeViolations(page);

    const replaced = answered(page);
    await field.setInputFiles({ name: 'logo.png', mimeType: 'image/png', buffer: png() });
    await replaced;
    await expect(page.getByText('Wacht op goedkeuring')).toBeVisible();
    const kept = page.getByRole('img', { name: 'Huidig logo' });
    await expect(kept).toHaveJSProperty('naturalWidth', 256);
    await expect(page.locator('[data-sidebar="header"] img')).toHaveAttribute('src', /^\/settings\/logo\/\d+$/);
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'logo-wacht');
});

test('the team approves or rejects each waiting logo, rejecting only with a reason', async ({ page }, testInfo) => {
    await page.goto('/_fixtures/beheer/logos');
    await expect(page.getByRole('heading', { level: 1, name: "Logo's" })).toBeVisible();
    await expect(page.getByRole('img', { name: 'Logo van Studentenvereniging Voorbeeld' })).toHaveJSProperty(
        'naturalWidth',
        256,
    );
    await expect(page.getByRole('button', { name: 'Goedkeuren' })).toHaveCount(2);
    await page.getByRole('button', { name: 'Afwijzen' }).first().click();
    const dialog = page.getByRole('dialog', { name: 'Logo van Studentenvereniging Voorbeeld afwijzen' });
    await expect(dialog).toBeVisible();
    await expect(dialog.getByText('Zet geen persoonsgegevens in de reden.')).toBeVisible();
    const reason = dialog.getByRole('textbox', { name: 'Reden' });
    await expect(reason).toHaveAttribute('required', '');
    await expect(reason).toHaveAttribute('maxlength', '500');
    await expectNoAxeViolations(page);
    await dialog.getByRole('button', { name: 'Annuleren' }).click();
    await expect(dialog).toBeHidden();
    await screenshot(page, testInfo, 'beheer-logos');

    await page.goto('/_fixtures/beheer/logos?state=empty');
    await expect(page.getByText("Geen logo's in afwachting.")).toBeVisible();
    await expectNoAxeViolations(page);
});
