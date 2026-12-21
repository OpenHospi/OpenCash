// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { spawnSync } from 'node:child_process';
import { generateKeyPairSync, randomBytes } from 'node:crypto';
import { appendFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';

import { expect, type Locator, type Page, type TestInfo } from '@playwright/test';

/**
 * Creates a vereniging with the console command, run by the binary global-setup.ts built, and
 * returns its tag, the penningmeester's address and the invitation link the e-mail carries (the
 * log mailer writes it to the command's output).
 */
export function invite(testInfo: TestInfo, { name = 'Studievereniging Proef', email = '' } = {}) {
    const binary = process.env.OPENCASH_BIN;
    if (!binary) throw new Error('global-setup.ts sets OPENCASH_BIN');
    const tag = `proef-${testInfo.project.name}-${testInfo.workerIndex}-${Date.now()}`;
    // Each journey has its own address, so the sign-in screen finds one account for it.
    const address = email || `sam.${tag}@example.test`;
    const run = spawnSync(binary, ['vereniging:create', name, 'Sam Proef', address, '2026-09-01'], {
        encoding: 'utf8',
        env: { ...process.env, MAIL_MAILER: 'log', LOG_CHANNEL: 'stderr', QUEUE_CONNECTION: 'sync' },
    });
    expect(run.status, run.stderr).toBe(0);
    const link = /https?:\/\/[^\s"\\]+\/invitations\/[^\s"\\]+/.exec(run.stderr)?.[0];
    expect(link).toBeTruthy();
    const url = new URL(link ?? '');
    return {
        tag,
        vereniging: url.searchParams.get('vereniging') ?? '',
        email: address,
        link: url.pathname + url.search,
    };
}

/** The log mailer's output of every queue run, which the workers of both projects share. */
const mailLog = path.join(tmpdir(), `opencash-e2e-mail-${process.env.E2E_PORT ?? 8123}.log`);

/**
 * Runs the queued jobs, as a worker would, until an invitation link of the vereniging with id `vereniging` shows
 * in the shared mail log after `since` (`mailLogEnd()` before the invitation was sent). A run may
 * take the jobs of another journey, so every run's output goes to one shared file.
 */
export async function queuedInvitation(vereniging: string, since: number) {
    const binary = process.env.OPENCASH_BIN;
    if (!binary) throw new Error('global-setup.ts sets OPENCASH_BIN');
    const pattern = new RegExp(
        `https?://[^\\s"\\\\]+/invitations/[^\\s"\\\\]*[?&]vereniging=${vereniging}&[^\\s"\\\\]+`,
        'g',
    );
    for (let attempt = 0; attempt < 20; attempt++) {
        const run = spawnSync(binary, ['queue:work', '--stop-when-empty'], {
            encoding: 'utf8',
            env: { ...process.env, MAIL_MAILER: 'log', LOG_CHANNEL: 'stderr', NO_COLOR: '1' },
        });
        expect(run.status, run.stderr).toBe(0);
        appendFileSync(mailLog, run.stderr);
        const link = readFileSync(mailLog, 'utf8').slice(since).match(pattern)?.at(-1);
        if (link) return new URL(link).pathname + new URL(link).search;
        await new Promise((resolve) => setTimeout(resolve, 500));
    }
    throw new Error(`no invitation of vereniging ${vereniging} was e-mailed`);
}

/**
 * Seeds a new vereniging with a user of every role and a member without one (`db:seed`, the
 * default seeder), and returns each user's invitation link, by the role in the
 * address `<role>@example.test` the e-mail goes to.
 */
export function seedCast() {
    const binary = process.env.OPENCASH_BIN;
    if (!binary) throw new Error('global-setup.ts sets OPENCASH_BIN');
    // Playwright sets FORCE_COLOR, which colours the log's fields; NO_COLOR keeps them plain to parse.
    const run = spawnSync(binary, ['db:seed'], {
        encoding: 'utf8',
        env: { ...process.env, MAIL_MAILER: 'log', LOG_CHANNEL: 'stderr', QUEUE_CONNECTION: 'sync', NO_COLOR: '1' },
    });
    expect(run.status, run.stderr).toBe(0);
    const invitations = run.stderr.split('\n').flatMap((line) => {
        const role = /to="[^"<]*<([\w-]+)@example\.test>"/.exec(line)?.[1];
        const link = /https?:\/\/[^\s"\\]+\/invitations\/[^\s"\\]+/.exec(line)?.[0];
        return role && link ? [{ role, link: new URL(link).pathname + new URL(link).search }] : [];
    });
    expect(invitations.map((invitation) => invitation.role)).toEqual([
        'penningmeester',
        'bestuur',
        'kascommissie',
        'aspirant',
        'lid',
    ]);
    return { invitations };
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
    const credentials = async () => (await client.send('WebAuthn.getCredentials', { authenticatorId })).credentials;
    return {
        /** Makes the authenticator pass or fail user verification from now on. */
        verifies: (isUserVerified: boolean) =>
            client.send('WebAuthn.setUserVerified', { authenticatorId, isUserVerified }),
        /** Takes the authenticator away, as a person who puts a device down. */
        remove: () => client.send('WebAuthn.removeVirtualAuthenticator', { authenticatorId }),
        /** Lists the credentials the authenticator holds. */
        credentials,
        /** Replaces the authenticator's credentials with `credential`. */
        holdsOnly: async (credential: Awaited<ReturnType<typeof credentials>>[number]) => {
            await client.send('WebAuthn.clearCredentials', { authenticatorId });
            await client.send('WebAuthn.addCredential', { authenticatorId, credential });
        },
    };
}

type Credential = Awaited<ReturnType<Awaited<ReturnType<typeof authenticator>>['credentials']>>[number];

/**
 * A passkey of the same account as `credential` with a new id and key that the server never
 * stored, as after a reset, and its id in base64url.
 */
export function unknownTwin(credential: Credential) {
    const id = randomBytes(16).toString('base64url');
    const privateKey = generateKeyPairSync('ec', { namedCurve: 'P-256' })
        .privateKey.export({ type: 'pkcs8', format: 'der' })
        .toString('base64');
    return {
        id,
        credential: {
            ...credential,
            credentialId: Buffer.from(id, 'base64url').toString('base64'),
            privateKey,
            signCount: 0,
        },
    };
}

/**
 * Records the credential id of each signalUnknownCredential the page sends, then passes it on to the
 * authenticator; returns a reader of the last one.
 */
export async function recordUnknownSignals(page: Page) {
    await page.addInitScript(() => {
        const signal = PublicKeyCredential.signalUnknownCredential.bind(PublicKeyCredential);
        PublicKeyCredential.signalUnknownCredential = async (options) => {
            sessionStorage.setItem('unknown', options.credentialId);
            return signal(options);
        };
    });
    return {
        last: () => page.evaluate(() => sessionStorage.getItem('unknown')),
        clear: () => page.evaluate(() => sessionStorage.removeItem('unknown')),
    };
}

/**
 * Returns a full-page PNG at `width` by at least `height`. The app layout scrolls inside `#main`,
 * so the viewport grows by what that container hides first. A lazy image below the fold would stay
 * empty, so every image loads before the shot.
 */
export async function fullPage(page: Page, width: number, height: number) {
    await page.setViewportSize({ width, height });
    const hidden = await page.evaluate(() => {
        const main = document.getElementById('main');
        return main ? main.scrollHeight - main.clientHeight : 0;
    });
    if (hidden > 0) {
        await page.setViewportSize({ width, height: height + hidden });
    }
    await page.evaluate(async () => {
        const images = [...document.images];
        for (const image of images) image.loading = 'eager';
        await Promise.all(
            images
                .filter((image) => !image.complete)
                .map(
                    (image) =>
                        new Promise((resolve) => {
                            image.addEventListener('load', resolve, { once: true });
                            image.addEventListener('error', resolve, { once: true });
                        }),
                ),
        );
        await document.fonts.ready;
    });
    return page.screenshot({ fullPage: true, animations: 'disabled' });
}

async function capture(page: Page, file: string, width: number, height: number) {
    writeFileSync(file, await fullPage(page, width, height));
}

/** Writes a screenshot of the page, on a desktop and on a phone, when OPENCASH_SCREENSHOTS names a folder. */
export async function screenshot(page: Page, testInfo: TestInfo, name: string) {
    const folder = process.env.OPENCASH_SCREENSHOTS;
    if (!folder) {
        return;
    }
    mkdirSync(folder, { recursive: true });
    const desktop = page.viewportSize() ?? { width: 1280, height: 720 };
    const file = (device: string) => path.join(folder, `${name}-${device}-${testInfo.project.name}.png`);
    await capture(page, file('desktop'), desktop.width, desktop.height);
    await capture(page, file('phone'), 390, 844);
    await page.setViewportSize(desktop);
}

/**
 * Signs in a new vereniging's penningmeester, at `email` when given, through the invitation: a
 * passkey, then the codes.
 */
export async function signInAsPenningmeester(page: Page, testInfo: TestInfo, email = '') {
    const { link } = invite(testInfo, { email });
    await authenticator(page, { transport: 'internal' });
    await page.goto(link);
    await page.getByRole('button', { name: 'Passkey aanmaken' }).click();
    const downloading = page.waitForEvent('download');
    await page.getByRole('button', { name: 'Downloaden' }).click();
    await downloading;
    const home = answered(page, '/home');
    await page.getByRole('button', { name: 'Verder naar OpenCash' }).click();
    await home;
    await expect(page.getByRole('heading', { level: 1, name: 'Overzicht' })).toBeVisible();
}

/**
 * Resolves once the server answered a GET of `path`, or without a path any Inertia visit: a link,
 * or the redirect after a form post. Start it before the click: under load the answer can come
 * later than an assertion polls for the page it renders.
 */
export function answered(page: Page, path?: string | RegExp) {
    return page.waitForResponse((response) => {
        const request = response.request();
        const pathname = new URL(response.url()).pathname;
        if (request.method() !== 'GET') return false;
        if (path === undefined) return response.headers()['x-inertia'] === 'true';
        return typeof path === 'string' ? pathname === path : path.test(pathname);
    });
}

/** Clicks `target` and waits for the server's answer to the visit the click starts. */
export async function clickThrough(page: Page, target: Locator) {
    const answer = answered(page);
    await target.click();
    await answer;
}

/**
 * Runs the queued jobs until the log mailer wrote a recovery code e-mailed after `since` (an offset
 * in the shared mail log), and returns that code. Another journey's run may take the job, so each
 * try reads the shared file again.
 */
export async function queuedRecoveryCode(since: number) {
    const binary = process.env.OPENCASH_BIN;
    if (!binary) throw new Error('global-setup.ts sets OPENCASH_BIN');
    for (let attempt = 0; attempt < 20; attempt++) {
        const run = spawnSync(binary, ['queue:work', '--stop-when-empty'], {
            encoding: 'utf8',
            env: { ...process.env, MAIL_MAILER: 'log', LOG_CHANNEL: 'stderr', NO_COLOR: '1' },
        });
        expect(run.status, run.stderr).toBe(0);
        appendFileSync(mailLog, run.stderr);
        const logged = readFileSync(mailLog, 'utf8').slice(since);
        const code = /herstelcode voor OpenCash[\s\S]*?(?<!\d)(\d{6})(?!\d)/.exec(logged)?.[1];
        if (code) return code;
        await new Promise((resolve) => setTimeout(resolve, 500));
    }
    throw new Error('no recovery code was e-mailed');
}

/** Returns where the shared mail log ends now, so a later read sees only what came after. */
export function mailLogEnd() {
    try {
        return readFileSync(mailLog, 'utf8').length;
    } catch {
        return 0;
    }
}
