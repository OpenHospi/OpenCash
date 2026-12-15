// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { defineConfig, devices } from '@playwright/test';

const port = 8123;

export default defineConfig({
    testDir: 'tests/e2e',
    forbidOnly: Boolean(process.env.CI),
    reporter: process.env.CI ? 'github' : 'list',
    use: { baseURL: `http://127.0.0.1:${port}` },
    projects: [
        { name: 'light', use: { ...devices['Desktop Chrome'], colorScheme: 'light' } },
        { name: 'dark', use: { ...devices['Desktop Chrome'], colorScheme: 'dark' } },
    ],
    webServer: {
        command: 'bash scripts/e2e/serve.sh',
        url: `http://127.0.0.1:${port}/up`,
        env: { SERVER_PORT: String(port) },
        timeout: 600_000,
        reuseExistingServer: !process.env.CI,
    },
});
