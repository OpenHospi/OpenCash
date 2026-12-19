// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { randomBytes } from 'node:crypto';
import { availableParallelism } from 'node:os';

import { defineConfig, devices } from '@playwright/test';

// scripts/dev/with-scratch-services.sh picks a free port, so journeys in two worktrees never share a server.
const port = Number(process.env.E2E_PORT ?? 8123);

// The journeys create verenigingen with the console command, whose links the server must accept:
// both sign with this key, name this address and keep sessions in the database.
process.env.APP_KEY ??= `base64:${randomBytes(32).toString('base64')}`;
process.env.APP_URL = `http://localhost:${port}`;
process.env.APP_ENV = 'local';
process.env.SESSION_DRIVER = 'database';
// The e-mail previews show the logo the server itself serves from public/mail/, named after the app.
process.env.APP_NAME = 'OpenCash';
process.env.MAIL_LOGO_URL = `http://localhost:${port}/mail/opencash-lockup.png`;
// The footer's legal line, with synthetic details.
process.env.OPENCASH_LEGAL_NAME = 'Stichting Voorbeeld';
process.env.OPENCASH_KVK = '12345678';
process.env.OPENCASH_ADDRESS = 'Voorbeeldstad';
process.env.OPENCASH_EMAIL = 'info@example.test';
// A synthetic Mollie Connect app, so the Koppelingen page offers the connection; the journey stops
// the browser at Mollie's authorize page.
process.env.MOLLIE_CLIENT_ID = 'app_SyntheticE2e';
process.env.MOLLIE_CLIENT_SECRET = 'synthetic-e2e-secret';
// VIES on a port that refuses the connection, so a saved btw-id never reaches the Commission and the
// page shows "VIES is niet bereikbaar" every run.
process.env.VIES_URL = 'http://127.0.0.1:9';
// Every worker's browser signs in from 127.0.0.1, so the server's limit per address (60 a minute)
// would count a parallel run as one client and answer 429; each worker gets that limit, and the
// limit per session stays as it is.
process.env.SIGN_IN_LIMIT_PER_ADDRESS = String(60 * availableParallelism());
// Every signup journey founds a vereniging from 127.0.0.1 too.
process.env.SIGNUP_LIMIT_PER_ADDRESS = '1000';
// The signup asks to accept the verwerkersovereenkomst and the gebruiksvoorwaarden while they are
// still a concept, so the journey ticks the box.
process.env.PROCESSING_AGREEMENT_REQUIRED = 'true';

export default defineConfig({
    testDir: 'tests/e2e',
    globalSetup: './tests/e2e/global-setup.ts',
    forbidOnly: Boolean(process.env.CI),
    // On CI a failed journey runs once more with a trace, which the e2e job uploads; a journey that
    // passes only on the retry still fails the run.
    retries: process.env.CI ? 1 : 0,
    failOnFlakyTests: Boolean(process.env.CI),
    reporter: process.env.CI ? 'github' : 'list',
    // WebAuthn binds a passkey to a host name, never an IP address (WebAuthn Level 3, 5.1.3).
    use: { baseURL: `http://localhost:${port}`, trace: 'on-first-retry' },
    projects: [
        { name: 'light', use: { ...devices['Desktop Chrome'], colorScheme: 'light' } },
        { name: 'dark', use: { ...devices['Desktop Chrome'], colorScheme: 'dark' } },
    ],
    webServer: {
        command: 'bash scripts/e2e/serve.sh',
        url: `http://localhost:${port}/up`,
        env: { SERVER_PORT: String(port) },
        timeout: 600_000,
        reuseExistingServer: !process.env.CI,
    },
});
