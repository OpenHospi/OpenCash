// SPDX-FileCopyrightText: Laravel Holdings Inc.
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { globSync, readFileSync } from 'node:fs';
import path from 'node:path';
import inertia from '@inertiajs/vite';
import { sentryVitePlugin } from '@sentry/bundler-plugins/vite';
import tailwindcss from '@tailwindcss/vite';
import react from '@vitejs/plugin-react';
import laravel from 'laravel-vite-plugin';
import { defineConfig, lazyPlugins, type Plugin } from 'vite-plus';

// Tailwind scans files, not the import graph, so a production build would carry the classes of the
// fixture pages (only a `--mode e2e` build has them) and of every ui component no page imports. A ui
// component counts as used when a module outside the fixture pages, or a used ui component, names
// it in a string; a false match only keeps a component in.
function productionSources(): Plugin {
    let exclusions = '';
    return {
        name: 'opencash:production-sources',
        enforce: 'pre',
        configResolved({ command, mode }) {
            if (command !== 'build' || mode === 'e2e') {
                return;
            }
            const ui = 'resources/js/components/ui/';
            const source = (files: string[]) => files.map((file) => readFileSync(file, 'utf8')).join('\n');
            const named = (code: string, file: string) =>
                new RegExp(`['"][^'"]*/${file.slice(ui.length, -'.tsx'.length)}['"]`).test(code);
            let code = source(
                globSync('resources/js/**/*.{ts,tsx}', { exclude: ['resources/js/pages/Fixtures/**', `${ui}*`] }),
            );
            let unused = globSync(`${ui}*.tsx`);
            for (let used = unused.filter((file) => named(code, file)); used.length > 0;) {
                unused = unused.filter((file) => !used.includes(file));
                code = source(used);
                used = unused.filter((file) => named(code, file));
            }
            exclusions = ['resources/js/pages/Fixtures', ...unused]
                .map((path) => `@source not '../../${path}';`)
                .join('\n');
        },
        transform(code, id) {
            return exclusions && id.split('?')[0].endsWith('/resources/css/app.css') ? `${code}\n${exclusions}` : null;
        },
    };
}

// The release build (release.yml) with SENTRY_AUTH_TOKEN creates the Sentry release, uploads its
// source maps to opencash-frontend and ships none. Their sources name files from the repository
// root (resources/js/...), the paths Sentry's code mapping resolves against OpenHospi/OpenCash.
const sentryToken = process.env.SENTRY_AUTH_TOKEN;
const sourceMaps = sentryToken
    ? {
          build: {
              sourcemap: 'hidden' as const,
              rollupOptions: {
                  output: {
                      sourcemapPathTransform: (source: string, map: string) =>
                          path.relative(process.cwd(), path.resolve(path.dirname(map), source)),
                  },
              },
          },
      }
    : {};

export default defineConfig({
    ...sourceMaps,
    lint: {
        // docs-site/ has its own dependencies and type check (ci.yml, docs); docs/specs/ is vendored.
        ignorePatterns: ['public/**', 'bootstrap/ssr/**', 'storage/**', 'target/**', 'docs-site/**', 'docs/specs/**'],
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
            'resources/css/vendor/**',
            'docs/specs/**',
            '.claude/**',
            '.agents/**',
            '.idea/**',
            '.github/**',
            // The server's cloud-init must stay under Hetzner's 32 KiB of user data.
            'deploy/**',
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
        // The SSR server answers the app on the same host only (deploy/hetzner, opencash-ssr.service).
        inertia({ ssr: { host: '127.0.0.1', sourcemap: false } }),
        react(),
        productionSources(),
        // One self-contained SSR bundle: the server runs `node bootstrap/ssr/app.js` without node_modules.
        { name: 'opencash:ssr-bundle', config: () => ({ ssr: { noExternal: true } }) },
        tailwindcss(),
        sentryToken
            ? sentryVitePlugin({
                  org: 'stichting-openhospi',
                  project: 'opencash-frontend',
                  url: 'https://de.sentry.io/',
                  authToken: sentryToken,
                  // The release's commits let "Fixes <SHORT-ID>" in a merged PR resolve the Sentry issue.
                  release: {
                      name: `opencash@${process.env.VERSION}`,
                      setCommits: { auto: true, ignoreMissing: true },
                  },
                  sourcemaps: { filesToDeleteAfterUpload: ['public/build/**/*.map'] },
                  telemetry: false,
              })
            : null,
    ]),
    server: {
        host: 'localhost',
        // The app writes to storage/ and Cargo to target/: neither is a change to the frontend.
        watch: { ignored: ['**/storage/**', '**/target/**'] },
    },
});
