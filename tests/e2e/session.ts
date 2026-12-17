// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { spawnSync } from 'node:child_process';
import { mkdirSync } from 'node:fs';
import path from 'node:path';

import { expect, type Page, type TestInfo } from '@playwright/test';

/**
 * Creates a vereniging with the console command and returns its slug and the invitation link the
 * e-mail carries (the log mailer writes it to the command's output).
 */
export function invite(testInfo: TestInfo) {
    const slug = `proef-${testInfo.project.name}-${testInfo.workerIndex}-${Date.now()}`;
    const run = spawnSync(
        'cargo',
        [
            'run',
            '--locked',
            '--quiet',
            '--',
            'vereniging:create',
            'Studievereniging Proef',
            'Sam Proef',
            'sam@example.test',
            '2026-09-01',
            '--slug',
            slug,
        ],
        {
            encoding: 'utf8',
            env: { ...process.env, MAIL_MAILER: 'log', LOG_CHANNEL: 'stderr', QUEUE_CONNECTION: 'sync' },
        },
    );
    expect(run.status, run.stderr).toBe(0);
    const link = /https?:\/\/[^\s"\\]+\/invitations\/[^\s"\\]+/.exec(run.stderr)?.[0];
    expect(link).toBeTruthy();
    return { slug, link: new URL(link ?? '').pathname + new URL(link ?? '').search };
}

/** Adds Chrome's virtual authenticator (DevTools WebAuthn domain) to the page. */
export async function authenticator(
    page: Page,
    options: { transport: 'internal' | 'usb' | 'cable'; isUserVerified?: boolean },
) {
    const client = await page.context().newCDPSession(page);
    await client.send('WebAuthn.enable');
    const { authenticatorId } = await client.send('WebAuthn.addVirtualAuthenticator', {
        options: {
            protocol: 'ctap2',
            transport: options.transport,
            hasResidentKey: true,
            hasUserVerification: true,
            isUserVerified: options.isUserVerified ?? true,
            automaticPresenceSimulation: true,
        },
    });
    return {
        /** Makes the authenticator pass or fail user verification from now on. */
        verifies: (isUserVerified: boolean) =>
            client.send('WebAuthn.setUserVerified', { authenticatorId, isUserVerified }),
        /** Takes the authenticator away, as a person who puts a device down. */
        remove: () => client.send('WebAuthn.removeVirtualAuthenticator', { authenticatorId }),
    };
}

/** Writes a screenshot of the page, on a desktop and on a phone, when OPENCASH_SCREENSHOTS names a folder. */
export async function screenshot(page: Page, testInfo: TestInfo, name: string) {
    const folder = process.env.OPENCASH_SCREENSHOTS;
    if (!folder) {
        return;
    }
    mkdirSync(folder, { recursive: true });
    const desktop = page.viewportSize();
    await page.screenshot({ path: path.join(folder, `${name}-desktop-${testInfo.project.name}.png`), fullPage: true });
    await page.setViewportSize({ width: 390, height: 844 });
    await page.screenshot({ path: path.join(folder, `${name}-phone-${testInfo.project.name}.png`), fullPage: true });
    if (desktop) {
        await page.setViewportSize(desktop);
    }
}

/** Signs in a new vereniging's penningmeester through the invitation: a passkey, then the codes. */
export async function signInAsPenningmeester(page: Page, testInfo: TestInfo) {
    const { link } = invite(testInfo);
    await authenticator(page, { transport: 'internal' });
    await page.goto(link);
    await page.getByRole('button', { name: 'Passkey aanmaken' }).click();
    const downloading = page.waitForEvent('download');
    await page.getByRole('button', { name: 'Downloaden' }).click();
    await downloading;
    await page.getByRole('button', { name: 'Verder naar OpenCash' }).click();
    await expect(page.getByRole('heading', { level: 1, name: 'Overzicht' })).toBeVisible();
}
