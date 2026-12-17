// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { spawnSync } from 'node:child_process';
import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';

import { expect, test } from '@playwright/test';

import { screens } from './screens';

/** The pages a browser reaches without signing in, next to every fixture screen. */
const paths = ['/', '/sign-in', ...screens.map((screen) => screen.path)];

// `props!` keeps each key as written (laravel-rust `inertia.md`), so a snake_case key or a field the
// page does not know reaches the page silently. TypeScript's excess property check on an object
// literal finds it: every page's props become a literal that must satisfy the page's own type.
test('every page receives only the props its TypeScript type declares', async ({ request }, testInfo) => {
    test.skip(testInfo.project.name !== 'light', 'the props are the same in every colour scheme');
    test.setTimeout(120_000);

    const checks: string[] = [];
    for (const [index, url] of paths.entries()) {
        const response = await request.get(url);
        expect(response.ok(), url).toBe(true);
        const page = inertiaPage(await response.text(), url);
        checks.push(
            `import type Page${index} from '@/pages/${page.component}';`,
            `// ${url}`,
            `(${JSON.stringify(page.props)}) satisfies PageProps<typeof Page${index}>;`,
        );
    }

    const directory = testInfo.outputPath('page-props');
    mkdirSync(directory, { recursive: true });
    const root = path.relative(directory, process.cwd());
    writeFileSync(
        path.join(directory, 'check.ts'),
        [
            "import type { InertiaConfig } from '@inertiajs/core';",
            "import type { Shell } from '@/components/app-sidebar';",
            // The shared props, the framework's errors and head tags, and the shell the app layout reads.
            "type Common = InertiaConfig['sharedPageProps'] & { errors?: Record<string, string>; head?: string[]; shell?: Shell };",
            'type PageProps<T> = (T extends (props: infer P) => unknown ? P : never) & Common;',
            ...checks,
        ].join('\n'),
    );
    writeFileSync(
        path.join(directory, 'tsconfig.json'),
        JSON.stringify({
            extends: path.join(root, 'tsconfig.json'),
            include: ['check.ts', path.join(root, 'resources/js/types/*.d.ts')],
        }),
    );

    const tsc = spawnSync('npx', ['tsc', '--noEmit', '-p', path.join(directory, 'tsconfig.json')], {
        encoding: 'utf8',
    });
    expect(tsc.stdout + tsc.stderr).toBe('');
    expect(tsc.status).toBe(0);
});

/** Reads the Inertia page object the server rendered into the HTML. */
function inertiaPage(html: string, url: string): { component: string; props: Record<string, unknown> } {
    const json = /<script[^>]*data-page="app"[^>]*>([\s\S]*?)<\/script>/.exec(html)?.[1];
    expect(json, `${url} renders an Inertia page`).toBeTruthy();

    return JSON.parse(json ?? '{}');
}
