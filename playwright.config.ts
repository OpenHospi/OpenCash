// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { randomBytes } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { availableParallelism } from 'node:os';

import { defineConfig, devices } from '@playwright/test';

// scripts/dev/with-scratch-services.sh picks a free port, so journeys in two worktrees never share a server.
const port = Number(process.env.E2E_PORT ?? 8123);

// The journeys create verenigingen with the console command, whose links the server must accept:
// both sign with this key, name this address and keep sessions in the database.
process.env.APP_KEY ??= `base64:${randomBytes(32).toString('base64')}`;
// The site and the app each on their own host, as in production; Chromium and Node resolve
// *.localhost to the loopback address (RFC 6761 6.3).
process.env.APP_URL = `http://app.opencash.localhost:${port}`;
process.env.SITE_URL = `http://opencash.localhost:${port}`;
process.env.APP_ENV = 'local';
process.env.SESSION_DRIVER = 'database';
// The synthetic environment the server shares with scripts/e2e/serve.sh, and the logo it serves itself.
for (const line of readFileSync('scripts/e2e/server.properties', 'utf8').split('\n')) {
    const [, key, value] = /^([A-Z_]+)=(.*)$/.exec(line) ?? [];
    if (key) {
        process.env[key] = value;
    }
}
process.env.MAIL_LOGO_URL = `${process.env.APP_URL}/mail/opencash-lockup.png`;
// Every worker's browser signs in from 127.0.0.1, so the server's limit per address (60 a minute)
// would count a parallel run as one client and answer 429; each worker gets that limit, and the
// limit per session stays as it is.
process.env.SIGN_IN_LIMIT_PER_ADDRESS = String(60 * availableParallelism());

export default defineConfig({
    testDir: 'tests/e2e',
    globalSetup: './tests/e2e/global-setup.ts',
    // Every journey stands on its own, so the CI shards split by test and spread the long ones.
    fullyParallel: true,
    forbidOnly: Boolean(process.env.CI),
    // On CI a failed journey runs once more with a trace, which the e2e job uploads; a journey that
    // passes only on the retry still fails the run.
    retries: process.env.CI ? 1 : 0,
    failOnFlakyTests: Boolean(process.env.CI),
    reporter: process.env.CI ? 'github' : 'list',
    // WebAuthn binds a passkey to a host name, never an IP address (WebAuthn Level 3, 5.1.3).
    use: { baseURL: process.env.APP_URL, trace: 'on-first-retry' },
    projects: [
        { name: 'light', use: { ...devices['Desktop Chrome'], colorScheme: 'light' } },
        // The axe scan judges every journey's pages in dark mode as well (tests/e2e/axe.ts), so only
        // the screen sweep and the theme setting run again in dark.
        {
            name: 'dark',
            use: { ...devices['Desktop Chrome'], colorScheme: 'dark' },
            testMatch: /\/(screens|theme)\.spec\.ts$/,
        },
        // WebKit has no virtual authenticator, so only the journeys with a stubbed navigator.credentials run there.
        { name: 'webkit', use: { ...devices['Desktop Safari'] }, testMatch: 'passkey-states.spec.ts' },
    ],
    webServer: {
        command: 'bash scripts/e2e/serve.sh',
        url: `http://localhost:${port}/up`,
        env: { SERVER_PORT: String(port) },
        timeout: 600_000,
        reuseExistingServer: !process.env.CI,
    },
});
