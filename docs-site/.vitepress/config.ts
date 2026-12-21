// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import type MarkdownIt from 'markdown-it';
import mermaid from 'mermaid';
import type { Plugin } from 'vite';
import { defineConfig, type DefaultTheme } from 'vitepress';

import { home } from './theme/home';

const site = path.dirname(path.dirname(fileURLToPath(import.meta.url)));
const repo = path.dirname(site);
const github = 'https://github.com/OpenHospi/OpenCash';

/**
 * The repository files the Technisch part publishes where they stand, with the language each is
 * written in. Every other file of the repository stays out of the site, docs/specs/ included.
 */
type Group = 'Technisch' | 'Beheer' | 'Juridisch';

const technical: { file: string; title: string; lang: 'nl' | 'en'; group: Group; concept?: boolean }[] = [
    { file: 'docs/README.md', title: 'Overview', lang: 'en', group: 'Technisch' },
    { file: 'docs/ARCHITECTURE.md', title: 'Architecture (draft)', lang: 'en', group: 'Technisch' },
    { file: 'docs/rules-as-code.md', title: 'Rules as code', lang: 'en', group: 'Technisch' },
    { file: 'docs/release.md', title: 'Release checklist', lang: 'en', group: 'Technisch' },
    { file: 'CONTRIBUTING.md', title: 'Contributing and the DCO', lang: 'en', group: 'Technisch' },
    { file: 'SECURITY.md', title: 'Security policy', lang: 'en', group: 'Technisch' },
    { file: 'docs/operations/database.md', title: 'PostgreSQL', lang: 'en', group: 'Beheer' },
    { file: 'docs/operations/openbao.md', title: 'OpenBao', lang: 'en', group: 'Beheer' },
    { file: 'docs/operations/sentry.md', title: 'Sentry', lang: 'en', group: 'Beheer' },
    { file: 'docs/operations/incident.md', title: 'Security incident', lang: 'en', group: 'Beheer' },
    { file: 'docs/legal/verwerkersovereenkomst.md', title: 'Verwerkersovereenkomst', lang: 'nl', group: 'Juridisch' },
    { file: 'docs/legal/privacyverklaring.md', title: 'Privacyverklaring', lang: 'nl', group: 'Juridisch' },
    { file: 'docs/legal/privacy-statement.md', title: 'Privacy statement', lang: 'en', group: 'Juridisch' },
    { file: 'docs/legal/belangenafweging.md', title: 'Belangenafweging', lang: 'nl', group: 'Juridisch' },
    {
        file: 'docs/legal/geheimhoudingsverklaring.md',
        title: 'Geheimhoudingsverklaring',
        lang: 'nl',
        group: 'Juridisch',
        concept: true,
    },
];
const published = new Set(technical.map((page) => page.file));
const english = new Set(technical.filter((page) => page.lang === 'en').map((page) => page.file));

/** Turns the allowlist into glob exclusions: every path beside an allowed one is left out. */
function exclusions(dir: string, keep: string[]): string[] {
    return readdirSync(path.join(repo, dir), { withFileTypes: true }).flatMap((entry) => {
        const rel = dir ? `${dir}/${entry.name}` : entry.name;
        if (keep.some((file) => file === rel)) return [];
        if (entry.isDirectory() && keep.some((file) => file.startsWith(`${rel}/`))) {
            return exclusions(rel, keep);
        }
        return entry.isDirectory() ? [`${rel}/**`] : [rel];
    });
}

const srcExclude = [
    ...exclusions('', [...published, 'docs-site']),
    'docs-site/node_modules/**',
    'docs-site/.vitepress/**',
    'docs-site/README.md',
];

/**
 * Points a relative link in a published repository file at GitHub when its target is not a page
 * of the site, so a reference to source code or an unpublished file still leads somewhere.
 */
function repositoryLinks(md: MarkdownIt) {
    md.core.ruler.after('inline', 'opencash-repository-links', (state) => {
        const source = path.relative(repo, (state.env as { path?: string }).path ?? '');
        if (!published.has(source)) return;
        for (const block of state.tokens) {
            for (const token of block.children ?? []) {
                const href = token.type === 'link_open' ? token.attrGet('href') : null;
                if (!href || /^[a-z]+:|^#|^\//i.test(href)) continue;
                const [target, hash] = href.split('#');
                const file = path.posix.normalize(path.posix.join(path.posix.dirname(source), target));
                if (published.has(file)) continue;
                token.attrSet('href', `${github}/blob/main/${file}${hash ? `#${hash}` : ''}`);
            }
        }
    });
}

/** Gives the draft mark of a legal text its own warning style, so no reader misses it. */
function conceptMark(md: MarkdownIt) {
    md.core.ruler.push('opencash-concept-mark', (state) => {
        const open = state.tokens.findIndex((token) => token.type === 'blockquote_open');
        if (open < 0) return;
        const inline = state.tokens.slice(open).find((token) => token.type === 'inline');
        if (inline?.content.includes('Concept, nog niet vastgesteld')) {
            state.tokens[open].attrJoin('class', 'concept-mark');
        }
    });
}

// The diagram types a mermaid fence may use (`.claude/memory/mermaid-diagrams.md`); renderSync
// draws only a preloaded type, so another type fails the build with a NotLoadedError. The base
// theme draws every colour from a CSS variable; the default one hard-codes a palette per subgraph.
mermaid.initialize({ theme: 'base' });
await mermaid.preload({ types: ['flowchart', 'sequence', 'state'], themes: ['base'] });

/**
 * Draws each mermaid fence as an inline SVG at build time, so the page needs no script and a fence
 * that does not parse fails the build. The colours come from the brand tokens through the
 * diagram's CSS variables (custom.css), so one SVG follows light and dark.
 */
function diagrams(md: MarkdownIt) {
    const fence = md.renderer.rules.fence!;
    md.renderer.rules.fence = (tokens, index, options, env, self) => {
        const token = tokens[index];
        if (token.info.trim() !== 'mermaid') return fence(tokens, index, options, env, self);
        const page = (env as { relativePath?: string }).relativePath ?? '';
        const line = (token.map?.[0] ?? 0) + 1;
        // NOTE: mermaid turns accTitle into the SVG's <title> and aria-labelledby, the name
        // WCAG 2.2 1.1.1 asks of an image (axe svg-img-alt).
        if (!/^\s*accTitle\s*:\s*\S/m.test(token.content)) {
            throw new Error(`${page}:${line}: mermaid: a diagram needs an accTitle line`);
        }
        try {
            const { svg } = mermaid.renderSync(token.content, { id: `diagram-${index}` });
            return `<div class="diagram">${svg}</div>\n`;
        } catch (error) {
            throw new Error(`${page}:${line}: mermaid: ${(error as Error).message}`);
        }
    };
}

/** Serves the brand's mark and favicon from assets/brand/, the one source of the brand files. */
function brandFiles(): Plugin {
    const files = ['favicon.svg', 'opencash-mark.svg'];
    const read = (file: string) => readFileSync(path.join(repo, 'assets/brand', file));
    return {
        name: 'opencash-brand-files',
        configureServer(server) {
            server.middlewares.use((request, response, next) => {
                const file = files.find((name) => request.url === `/${name}`);
                if (!file) return next();
                response.setHeader('Content-Type', 'image/svg+xml');
                response.end(read(file));
            });
        },
        generateBundle() {
            for (const file of files) {
                this.emitFile({ type: 'asset', fileName: file, source: read(file) });
            }
        },
    };
}

/**
 * Fails the build when a link on the home page leads to a missing page or heading. VitePress checks
 * the links in Markdown only, and the home page's links live in theme/home.ts.
 */
function checkHomeLinks(outDir: string) {
    const dead = Object.values(home)
        .flatMap((page) => [...page.questions, ...page.tiles, { link: page.technicalLink }])
        .map(({ link }) => link)
        .filter((link) => {
            const [route, hash] = link.split('#');
            let html: string;
            try {
                html = readFileSync(path.join(outDir, `${route}.html`), 'utf8');
            } catch {
                return true;
            }
            return hash !== undefined && !html.includes(`id="${hash}"`);
        });
    if (dead.length) throw new Error(`The home page links to missing pages or headings: ${dead.join(', ')}`);
}

const technischSidebar: DefaultTheme.SidebarItem[] = (['Technisch', 'Beheer', 'Juridisch'] as const).map((group) => ({
    text: group,
    items: technical
        .filter((page) => page.group === group)
        .map((page) => ({
            text: page.concept ? `${page.title} (concept)` : page.title,
            link: `/${page.file.replace(/\.md$/, '')}`,
        })),
}));

const handleiding: DefaultTheme.SidebarItem[] = [
    {
        text: 'Beginnen',
        items: [
            { text: 'Aan de slag', link: '/handleiding/aan-de-slag' },
            { text: 'Inloggen', link: '/handleiding/inloggen' },
            { text: 'Je vereniging aanmelden', link: '/handleiding/aanmelden' },
            { text: 'Overstappen van een ander pakket', link: '/handleiding/overstappen' },
            { text: 'Overstappen vanuit Excel', link: '/handleiding/overstappen-vanuit-excel' },
            { text: 'Overzicht', link: '/handleiding/overzicht' },
        ],
    },
    {
        text: 'Boekhouden',
        items: [
            { text: 'Boeken', link: '/handleiding/boeken' },
            { text: 'Te verwerken', link: '/handleiding/te-verwerken' },
            { text: 'Bankrekeningen en afschriften', link: '/handleiding/bank' },
            { text: 'Documenten', link: '/handleiding/documenten' },
            { text: 'Relaties', link: '/handleiding/relaties' },
            { text: 'Kas en kasopname', link: '/handleiding/kas' },
            { text: 'Declaraties', link: '/handleiding/declaraties' },
            { text: 'Betalingen aan personen', link: '/handleiding/betalingen-aan-personen' },
            { text: 'Vaste activa', link: '/handleiding/vaste-activa' },
            { text: 'Beginbalans', link: '/handleiding/beginbalans' },
        ],
    },
    {
        text: 'Plannen en rapporteren',
        items: [
            { text: 'Kostenplaatsen', link: '/handleiding/kostenplaatsen' },
            { text: 'Begroting', link: '/handleiding/begroting' },
            { text: 'Rapporten', link: '/handleiding/rapporten' },
            { text: 'Btw en vpb', link: '/handleiding/btw-en-vpb' },
            { text: 'Jaarafsluiting', link: '/handleiding/jaarafsluiting' },
        ],
    },
    {
        text: 'Koppelingen',
        items: [
            { text: 'Ponto', link: '/handleiding/ponto' },
            { text: 'Mollie', link: '/handleiding/mollie' },
            { text: 'Congressus', link: '/handleiding/congressus' },
            { text: 'Recommand (Peppol)', link: '/handleiding/recommand' },
            { text: 'Inloggen via je vereniging', link: '/handleiding/inloggen-via-je-vereniging' },
            { text: 'MCP-koppeling', link: '/handleiding/mcp-koppeling' },
        ],
    },
    {
        text: 'Beheer',
        items: [
            { text: 'Gegevens van de vereniging', link: '/handleiding/vereniging' },
            { text: 'Gebruikers en rollen', link: '/handleiding/gebruikers-en-rollen' },
            { text: 'Mijn account', link: '/handleiding/mijn-account' },
            { text: 'Passkeys en herstelcodes', link: '/handleiding/passkeys' },
            { text: 'Rekeningschema en boekjaren', link: '/handleiding/rekeningschema-en-boekjaren' },
            { text: 'Export en opzeggen', link: '/handleiding/export-en-opzeggen' },
            { text: 'Veiligheid en privacy', link: '/handleiding/veiligheid-en-privacy' },
        ],
    },
];

const manual: DefaultTheme.SidebarItem[] = [
    {
        text: 'Start',
        items: [
            { text: 'Getting started', link: '/en/manual/getting-started' },
            { text: 'Signing in', link: '/en/manual/signing-in' },
            { text: 'Signing up your association', link: '/en/manual/signing-up' },
            { text: 'Switching from another package', link: '/en/manual/switching' },
            { text: 'Switching from Excel', link: '/en/manual/switching-from-excel' },
            { text: 'Overview', link: '/en/manual/overview' },
        ],
    },
    {
        text: 'Bookkeeping',
        items: [
            { text: 'Booking', link: '/en/manual/booking' },
            { text: 'To process', link: '/en/manual/to-process' },
            { text: 'Bank accounts and statements', link: '/en/manual/bank' },
            { text: 'Documents', link: '/en/manual/documents' },
            { text: 'Relations', link: '/en/manual/relations' },
            { text: 'Cash and cash counts', link: '/en/manual/cash' },
            { text: 'Expense claims', link: '/en/manual/expense-claims' },
            { text: 'Payments to people', link: '/en/manual/payments-to-people' },
            { text: 'Fixed assets', link: '/en/manual/fixed-assets' },
            { text: 'Opening balance', link: '/en/manual/opening-balance' },
        ],
    },
    {
        text: 'Planning and reports',
        items: [
            { text: 'Cost centres', link: '/en/manual/cost-centres' },
            { text: 'Budget', link: '/en/manual/budget' },
            { text: 'Reports', link: '/en/manual/reports' },
            { text: 'Btw and vpb', link: '/en/manual/vat' },
            { text: 'Year end', link: '/en/manual/year-end' },
        ],
    },
    {
        text: 'Integrations',
        items: [
            { text: 'Ponto', link: '/en/manual/ponto' },
            { text: 'Mollie', link: '/en/manual/mollie' },
            { text: 'Congressus', link: '/en/manual/congressus' },
            { text: 'Recommand (Peppol)', link: '/en/manual/recommand' },
            { text: 'Association sign-in', link: '/en/manual/association-sign-in' },
            { text: 'MCP connection', link: '/en/manual/mcp-connection' },
        ],
    },
    {
        text: 'Administration',
        items: [
            { text: 'Association details', link: '/en/manual/association' },
            { text: 'Users and roles', link: '/en/manual/users-and-roles' },
            { text: 'My account', link: '/en/manual/my-account' },
            { text: 'Passkeys and recovery codes', link: '/en/manual/passkeys' },
            { text: 'Chart of accounts and financial years', link: '/en/manual/chart-and-years' },
            { text: 'Export and leaving', link: '/en/manual/export-and-leaving' },
            { text: 'Security and privacy', link: '/en/manual/security-and-privacy' },
        ],
    },
];

export default defineConfig({
    title: 'OpenCash',
    description: 'Handleiding en technische documentatie van OpenCash, gratis boekhouding voor verenigingen.',
    // The repository root is the source, so the Technisch pages render from their own files.
    srcDir: '..',
    srcExclude,
    rewrites: { 'docs-site/:rest*': ':rest*' },
    additionalConfig: {},
    cleanUrls: true,
    lastUpdated: true,
    sitemap: { hostname: 'https://docs.opencash.nl' },
    head: [
        ['link', { rel: 'icon', type: 'image/svg+xml', href: '/favicon.svg' }],
        // The brand tokens follow data-theme; this sets it before the first paint from the same
        // stored choice VitePress reads for its dark class.
        [
            'script',
            {},
            "{const a=localStorage.getItem('vitepress-theme-appearance')||'auto';" +
                "const d=a==='auto'?matchMedia('(prefers-color-scheme: dark)').matches:a==='dark';" +
                "document.documentElement.dataset.theme=d?'dark':'light'}",
        ],
    ],
    vite: {
        // The repository root holds the application's own Vite config and environment files.
        configFile: false,
        envDir: site,
        publicDir: path.join(site, 'public'),
        plugins: [brandFiles()],
        // A page outside docs-site/ imports Vue from here; the repository root has no Vue.
        resolve: {
            alias: [
                { find: /^vue($|\/.*)/, replacement: path.join(site, 'node_modules/vue$1') },
                {
                    find: /^.*\/VPDocFooterLastUpdated\.vue$/,
                    replacement: path.join(site, '.vitepress/theme/LastUpdated.vue'),
                },
            ],
        },
    },
    markdown: {
        config(md) {
            md.use(repositoryLinks);
            md.use(conceptMark);
            md.use(diagrams);
        },
    },
    buildEnd(siteConfig) {
        checkHomeLinks(siteConfig.outDir);
    },
    transformPageData(pageData) {
        if (english.has(pageData.filePath)) {
            pageData.frontmatter.lang = 'en-GB';
        }
    },
    transformHtml(code, _id, { pageData }) {
        const lang = pageData.frontmatter.lang as string | undefined;
        return lang ? code.replace(/<html lang="[^"]*"/, `<html lang="${lang}"`) : code;
    },
    locales: {
        root: {
            label: 'Nederlands',
            lang: 'nl-NL',
            themeConfig: {
                nav: [
                    { text: 'Handleiding', link: '/handleiding/aan-de-slag', activeMatch: '^/handleiding/' },
                    { text: 'Technisch', link: '/docs/README', activeMatch: '^/(docs|SECURITY|CONTRIBUTING)' },
                ],
                sidebar: {
                    '/handleiding/': handleiding,
                    '/docs/': technischSidebar,
                    '/SECURITY': technischSidebar,
                    '/CONTRIBUTING': technischSidebar,
                },
                outline: { label: 'Op deze pagina', level: [2, 3] },
                docFooter: { prev: 'Vorige', next: 'Volgende' },
                editLink: {
                    pattern: ({ filePath }) => `https://github.com/OpenHospi/OpenCash/edit/main/${filePath}`,
                    text: 'Verbeter deze pagina op GitHub',
                },
                lastUpdated: { text: 'Bijgewerkt op' },
                darkModeSwitchLabel: 'Weergave',
                lightModeSwitchTitle: 'Licht',
                darkModeSwitchTitle: 'Donker',
                sidebarMenuLabel: 'Menu',
                returnToTopLabel: 'Naar boven',
                langMenuLabel: 'Taal',
                skipToContentLabel: 'Naar de inhoud',
                notFound: {
                    title: 'Pagina niet gevonden',
                    quote: 'Deze pagina bestaat niet. Controleer het adres.',
                    linkText: 'Naar de startpagina',
                    linkLabel: 'Naar de startpagina',
                },
            },
        },
        en: {
            label: 'English',
            lang: 'en-GB',
            link: '/en/',
            description: 'Manual and technical documentation of OpenCash, free bookkeeping for associations.',
            themeConfig: {
                nav: [
                    { text: 'Manual', link: '/en/manual/getting-started', activeMatch: '^/en/manual/' },
                    { text: 'Technical', link: '/docs/README' },
                ],
                sidebar: { '/en/manual/': manual },
                outline: { label: 'On this page', level: [2, 3] },
                footer: { message: 'OpenCash is free and open source under the MIT licence.' },
                editLink: {
                    pattern: ({ filePath }) => `https://github.com/OpenHospi/OpenCash/edit/main/${filePath}`,
                    text: 'Improve this page on GitHub',
                },
                lastUpdated: { text: 'Updated on' },
                notFound: {
                    title: 'Page not found',
                    quote: 'This page does not exist. Check the address.',
                    linkText: 'To the home page',
                    linkLabel: 'To the home page',
                },
            },
        },
    },
    themeConfig: {
        // The two languages have their own page names, so the language menu opens the other home page.
        i18nRouting: false,
        logo: { light: '/opencash-mark.svg', dark: '/opencash-mark.svg', alt: '' },
        search: {
            provider: 'local',
            options: {
                locales: {
                    root: {
                        translations: {
                            button: { buttonText: 'Zoeken', buttonAriaLabel: 'Zoeken' },
                            modal: {
                                displayDetails: 'Details tonen',
                                resetButtonTitle: 'Wissen',
                                backButtonTitle: 'Sluiten',
                                noResultsText: 'Niets gevonden voor',
                                footer: {
                                    selectText: 'kiezen',
                                    navigateText: 'bladeren',
                                    closeText: 'sluiten',
                                },
                            },
                        },
                    },
                },
            },
        },
        socialLinks: [{ icon: 'github', link: github, ariaLabel: 'OpenCash op GitHub' }],
        footer: { message: 'OpenCash is gratis en open source onder de MIT-licentie.' },
    },
});
