// SPDX-FileCopyrightText: Laravel Holdings Inc.
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only AND MIT

import inertia from '@inertiajs/vite';
import tailwindcss from '@tailwindcss/vite';
import react from '@vitejs/plugin-react';
import laravel from 'laravel-vite-plugin';
import { defineConfig, lazyPlugins } from 'vite-plus';

export default defineConfig({
    lint: {
        ignorePatterns: ['public/**', 'bootstrap/ssr/**', 'storage/**', 'target/**'],
        options: { denyWarnings: true, typeAware: true, typeCheck: true },
    },
    // The Playwright journeys under tests/e2e run apart, with `npm run test:e2e`.
    test: { include: ['resources/js/**/*.test.ts'] },
    fmt: {
        printWidth: 120,
        tabWidth: 4,
        singleQuote: true,
        // Only the frontend sources are ours to format: vendored corpora keep their
        // upstream bytes, and the tooling and assistant trees keep their own style.
        ignorePatterns: [
            '**/*.md',
            'resources/views/**',
            'docs/specs/**',
            '.claude/**',
            '.agents/**',
            '.idea/**',
            '.github/**',
            '.mcp.json',
            'public/**',
            'storage/**',
            'target/**',
            'REUSE.toml',
            '*.toml',
        ],
    },
    plugins: lazyPlugins(() => [
        laravel({
            input: 'resources/js/app.tsx',
            refresh: ['resources/views/**'],
            // The Rust server uses HTTP by default.
            detectTls: false,
        }),
        inertia(),
        react(),
        tailwindcss(),
    ]),
    server: {
        host: 'localhost',
        // The app writes to storage/ and Cargo to target/: neither is a change to the frontend.
        watch: { ignored: ['**/storage/**', '**/target/**'] },
    },
});
