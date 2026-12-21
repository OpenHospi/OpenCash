// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { spawnSync } from 'node:child_process';
import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';

import { expect, test, type Page, type Response, type TestInfo } from '@playwright/test';

import { screens } from './screens';
import { authenticator, seedCast } from './session';

/** An Inertia page object as the server sent it, with the address that asked for it. */
type Seen = { url: string; component: string; props: Record<string, unknown> };

// `props!` keeps each key as written (laravel-rust `inertia.md`), so a snake_case key or a field the
// page does not know reaches the page silently. TypeScript's excess property check on an object
// literal finds it: every page's props become a literal that must satisfy the page's own type.
// Each role walks in a test of its own, so the walks run on several workers and shards.
test.describe.configure({ mode: 'parallel' });

test('every guest page receives only the props its TypeScript type declares', async ({ request }, testInfo) => {
    test.skip(testInfo.project.name !== 'light', 'the props are the same in every colour scheme');

    const guestPaths = [
        ...pageRoutes()
            .filter((route) => !route.signedIn)
            .flatMap((route) => fill(route.uri, {}) ?? []),
        ...screens.map((screen) => screen.path),
    ];
    const seen: Seen[] = [];
    for (const url of guestPaths) {
        const response = await request.get(url);
        expect(response.ok(), url).toBe(true);
        // A route that answers JSON (the sign-in dialog's list of verenigingen) renders no page.
        if (response.headers()['content-type']?.startsWith('application/json')) continue;
        seen.push({ url, ...inertiaPage(await response.text(), url) });
    }

    typecheck(seen, testInfo);
});

for (const role of ['penningmeester', 'bestuur', 'kascommissie', 'aspirant', 'lid']) {
    test(`every page the ${role} sees receives only the props its TypeScript type declares`, async ({
        browser,
    }, testInfo) => {
        test.skip(testInfo.project.name !== 'light', 'the props are the same in every colour scheme');
        test.setTimeout(300_000);

        // The role signs in through its invitation, as a person does, then walks every signed-in
        // route and every link the pages offer.
        const link = seedCast().invitations.find((invitation) => invitation.role === role)?.link ?? '';
        const context = await browser.newContext();
        const page = await context.newPage();
        const pending: Promise<Seen | undefined>[] = [];
        page.on('response', (response) => pending.push(readPage(response, role)));

        await authenticator(page, { transport: 'internal' });
        await page.goto(link);
        await page.getByRole('button', { name: 'Passkey aanmaken' }).click();
        const downloading = page.waitForEvent('download');
        await page.getByRole('button', { name: 'Downloaden' }).click();
        await downloading;
        await page.getByRole('button', { name: 'Verder naar OpenCash' }).click();
        await expect(page).toHaveURL(/\/home$/);
        await walk(
            page,
            pageRoutes()
                .filter((route) => route.signedIn)
                .flatMap((route) => fill(route.uri, {}) ?? []),
        );

        const seen = (await Promise.all(pending)).filter((page) => page !== undefined);
        await context.close();
        expect(
            seen.map((page) => page.component),
            role,
        ).toEqual(expect.arrayContaining(['Auth/Enrol', 'Auth/RecoveryCodes', 'Home']));

        typecheck(seen, testInfo);
    });
}

/** The GET routes that render a page, from the server's own route list, without the fixtures. */
function pageRoutes() {
    const binary = process.env.OPENCASH_BIN;
    if (!binary) throw new Error('global-setup.ts sets OPENCASH_BIN');
    const run = spawnSync(binary, ['route:list', '--json', '-v'], { encoding: 'utf8' });
    expect(run.status, run.stderr).toBe(0);
    const routes = JSON.parse(run.stdout) as {
        methods: string[];
        uri: string;
        domain?: string | null;
        middleware: string[];
    }[];
    // A route on a host of its own (the site, the app) is asked on that host, at the server's port.
    const { protocol, port } = new URL(process.env.APP_URL ?? '');

    return routes
        .filter(
            (route) =>
                route.methods.includes('GET') &&
                !route.uri.startsWith('/_fixtures') &&
                route.middleware.some((middleware) => middleware.endsWith('::HandleInertiaRequests')),
        )
        .map((route) => ({
            uri: route.domain ? `${protocol}//${route.domain}:${port}${route.uri}` : route.uri,
            signedIn: route.middleware.some((middleware) => middleware.endsWith('::Authenticate')),
        }));
}

/** Fills a route's parameters, or returns undefined when one has no known value. */
function fill(uri: string, values: Record<string, string>): string | undefined {
    let unknown = false;
    const filled = uri.replaceAll(/\{(\w+)\}/g, (_, name: string) => {
        unknown ||= !(name in values);
        return values[name] ?? '';
    });

    return unknown ? undefined : filled;
}

/** Visits each path and every same-origin link the visited pages offer, each once. */
async function walk(page: Page, start: string[]) {
    const origin = new URL(page.url()).origin;
    const queue = [...start];
    const visited = new Set<string>();
    for (let url = queue.shift(); url !== undefined; url = queue.shift()) {
        if (visited.has(url)) continue;
        visited.add(url);
        expect(visited.size, 'the walk stays within a sane number of pages').toBeLessThan(200);
        await page.goto(url);
        await page.waitForLoadState('networkidle');
        const links = await page
            .locator('a[href]:not([download])')
            .evaluateAll((anchors) => anchors.map((anchor) => (anchor as HTMLAnchorElement).href));
        for (const link of links) {
            const target = new URL(link);
            const next = target.pathname + target.search;
            if (target.origin === origin && !target.pathname.startsWith('/_fixtures') && !visited.has(next)) {
                queue.push(next);
            }
        }
    }
}

/** Reads the page object of a full page load or an Inertia visit; a partial reload sends only some props. */
async function readPage(response: Response, role: string): Promise<Seen | undefined> {
    const request = response.request();
    const headers = await request.allHeaders();
    const type = response.headers()['content-type'] ?? '';
    if (response.status() >= 300 && response.status() < 400) return undefined;
    if ('x-inertia-partial-data' in headers || 'x-inertia-partial-except' in headers) return undefined;

    const url = `${role} ${new URL(response.url()).pathname}`;
    if (response.headers()['x-inertia'] === 'true' && type.includes('json')) {
        const page = (await response.json()) as { component: string; props: Record<string, unknown> };
        return { url, component: page.component, props: page.props };
    }
    if (request.resourceType() === 'document' && type.includes('text/html')) {
        return { url, ...inertiaPage(await response.text(), url) };
    }

    return undefined;
}

/** Reads the Inertia page object the server rendered into the HTML. */
function inertiaPage(html: string, url: string): { component: string; props: Record<string, unknown> } {
    const json = /<script[^>]*data-page="app"[^>]*>([\s\S]*?)<\/script>/.exec(html)?.[1];
    expect(json, `${url} renders an Inertia page`).toBeTruthy();
    const page = JSON.parse(json ?? '{}') as { component: string; props: Record<string, unknown> };

    return { component: page.component, props: page.props };
}

/** Writes every page's props as a literal that must satisfy its page's type, and runs tsc on it. */
function typecheck(seen: Seen[], testInfo: TestInfo) {
    // Inside the repository, so tsc finds its node_modules types whatever --output points at.
    const directory = path.join(process.cwd(), 'node_modules', '.cache', 'page-props', testInfo.testId);
    const checks = new Map<string, string>();
    const components = [...new Set(seen.map((page) => page.component))];
    for (const page of seen) {
        const literal = JSON.stringify(page.props);
        const index = components.indexOf(page.component);
        checks.set(
            `${page.component} ${literal}`,
            `// ${page.url}\n(${literal}) satisfies PageProps<typeof Page${index}>;`,
        );
    }

    mkdirSync(directory, { recursive: true });
    const root = path.relative(directory, process.cwd());
    writeFileSync(
        path.join(directory, 'check.ts'),
        [
            "import type { InertiaConfig } from '@inertiajs/core';",
            "import type { Shell } from '@/components/app-sidebar';",
            ...components.map((component, index) => `import type Page${index} from '@/pages/${component}';`),
            // The shared props, the framework's errors and head tags, and the shell the app layout reads.
            "type Common = InertiaConfig['sharedPageProps'] & { errors?: Record<string, string>; head?: string[]; shell?: Shell };",
            'type PageProps<T> = (T extends (props: infer P) => unknown ? P : never) & Common;',
            ...checks.values(),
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
}
