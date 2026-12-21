// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import type { Page } from '@playwright/test';

/** The synthetic receipt `name` of the fixture pages as a PNG, drawn by the browser. */
export async function fixtureReceipt(page: Page, name: string) {
    const encoded = await page.evaluate(async (source) => {
        const image = new Image();
        image.src = source;
        await image.decode();
        const canvas = document.createElement('canvas');
        canvas.width = image.naturalWidth * 2;
        canvas.height = image.naturalHeight * 2;
        canvas.getContext('2d')?.drawImage(image, 0, 0, canvas.width, canvas.height);
        return canvas.toDataURL('image/png').split(',')[1] ?? '';
    }, `/_fixtures/bon/${name}`);
    return Buffer.from(encoded, 'base64');
}
