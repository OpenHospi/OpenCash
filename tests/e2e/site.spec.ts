// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { chooseLanguage } from './language-menu';
import { clickThrough, screenshot } from './session';

// The public site's own host.
test.use({ baseURL: process.env.SITE_URL });

const pages = [
    { path: '/', title: 'OpenCash: gratis boekhouding voor verenigingen', heading: 'Voor studenten, door studenten.' },
    { path: '/functies', title: 'Functies - OpenCash', heading: 'Functies' },
    { path: '/veiligheid', title: 'Veiligheid en privacy - OpenCash', heading: 'Veiligheid en privacy' },
    { path: '/over', title: 'Over OpenCash - OpenCash', heading: 'Over OpenCash' },
    { path: '/contact', title: 'Contact - OpenCash', heading: 'Contact' },
    {
        path: '/juridisch/privacyverklaring',
        title: 'Privacyverklaring - OpenCash',
        heading: 'Privacyverklaring OpenCash',
    },
    {
        path: '/juridisch/verwerkersovereenkomst',
        title: 'Verwerkersovereenkomst - OpenCash',
        heading: 'Verwerkersovereenkomst OpenCash',
    },
    {
        path: '/juridisch/gebruiksvoorwaarden',
        title: 'Gebruiksvoorwaarden - OpenCash',
        heading: 'Gebruiksvoorwaarden OpenCash',
    },
    { path: '/juridisch/export', title: 'Export en overstappen - OpenCash', heading: 'Export en overstappen' },
    {
        path: '/juridisch/model-dpia',
        title: 'Model-DPIA - OpenCash',
        heading: 'Model-DPIA: de boekhouding van jullie vereniging in OpenCash',
    },
    {
        path: '/juridisch/model-privacyverklaring',
        title: 'Modelparagraaf privacyverklaring - OpenCash',
        heading: 'Modelparagraaf voor jullie privacyverklaring: de boekhouding in OpenCash',
    },
    {
        path: '/juridisch/model-register',
        title: 'Model-register van verwerkingen - OpenCash',
        heading: 'Model-register van verwerkingen: de boekhouding in OpenCash',
    },
    { path: '/juridisch/toegankelijkheid', title: 'Toegankelijkheid - OpenCash', heading: 'Accessibility' },
    { path: '/juridisch/kwetsbaarheid-melden', title: 'Kwetsbaarheid melden - OpenCash', heading: 'Security policy' },
];

for (const { path, title, heading } of pages) {
    test(`${path} has its title, one heading, the footer and no axe violation at 1440 and 390 px`, async ({
        page,
    }, testInfo) => {
        const hosts = new Set<string>();
        page.on('request', (request) => hosts.add(new URL(request.url()).host));
        await page.setViewportSize({ width: 1440, height: 900 });
        await page.goto(path);

        await expect(page).toHaveTitle(title);
        await expect(page.locator('link[rel=canonical]')).toHaveAttribute(
            'href',
            new RegExp(`${path === '/' ? '' : path}$`),
        );
        await expect(page.locator('meta[name=description]')).toHaveAttribute('content', /.+/);
        await expect(page.getByRole('heading', { level: 1 })).toHaveText(heading);
        const footer = page.getByRole('contentinfo');
        await expect(footer.getByRole('navigation', { name: 'Voettekst' })).toBeVisible();
        await expect(footer.getByRole('link', { name: 'Privacyverklaring' })).toHaveAttribute(
            'href',
            '/juridisch/privacyverklaring',
        );
        await expectNoAxeViolations(page);
        await screenshot(page, testInfo, `site${path === '/' ? '-home' : path.replaceAll('/', '-')}`);

        await page.setViewportSize({ width: 320, height: 800 });
        expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(320);
        await page.setViewportSize({ width: 390, height: 844 });
        await expectNoAxeViolations(page);

        expect([...hosts]).toEqual([new URL(page.url()).host]);
    });
}

test('the menu marks the current page and the footer names the stichting', async ({ page }) => {
    await page.goto('/functies');
    const menu = page.getByRole('navigation', { name: 'Site' });
    await expect(menu.getByRole('link', { name: 'Functies' })).toHaveAttribute('aria-current', 'page');
    await expect(page.locator('a[aria-current=page]')).toHaveCount(1);

    // The details come from the OPENCASH_* settings of playwright.config.ts.
    const footer = page.getByRole('contentinfo');
    await expect(footer).toContainText('Stichting Voorbeeld');
    await expect(footer).toContainText('KvK-nummer 12345678');
    await expect(footer).toContainText('Voorbeeldstad');
    await expect(footer.getByRole('link', { name: 'info@example.test' })).toHaveAttribute(
        'href',
        'mailto:info@example.test',
    );

    await clickThrough(menu.getByRole('link', { name: 'Contact' }));
    await expect(page).toHaveURL('/contact');
    await expect(page.getByRole('main').getByRole('link', { name: 'info@example.test' })).toBeVisible();
    await expect(page.locator('main form')).toHaveCount(0);
});

test('planned work is marked as coming, never as built', async ({ page }, testInfo) => {
    await page.goto('/functies');
    for (const name of ['Bank', 'Declaraties', 'Koppelingen']) {
        await expect(page.getByRole('heading', { level: 2, name })).not.toContainText('Binnenkort');
    }
    const planned = page.getByRole('region', { name: 'Wat er nog komt' }).getByRole('listitem');
    await expect(planned).toHaveCount(2);
    for (const item of await planned.all()) {
        await expect(item).toContainText('Binnenkort');
    }
    for (const name of [
        'Een nieuwe boeking Geld uit met de bon ernaast',
        'De pagina Documenten',
        'De pagina Te verwerken met Congressus-facturen en de bankrekeningen',
        'Een declaratie beoordelen',
        'De pagina Koppelingen met een kaart per koppeling',
    ]) {
        const image = page.getByRole('img', { name });
        await image.scrollIntoViewIfNeeded();
        await expect.poll(() => image.evaluate((element: HTMLImageElement) => element.naturalWidth)).toBeGreaterThan(0);
    }
    await screenshot(page, testInfo, 'site-functies-loaded');
});

test('the Koppelingen section names the MCP connection and links its manual in each language', async ({ page }) => {
    await page.goto('/functies');
    const nl = page.getByRole('region', { name: 'Koppelingen' });
    await expect(nl).toContainText('staat uit tot de penningmeester hem aanzet');
    await expect(nl.getByRole('link', { name: 'Handleiding' })).toHaveAttribute(
        'href',
        'https://docs.opencash.nl/handleiding/mcp-koppeling',
    );

    await chooseLanguage(page, 'English');
    const en = page.getByRole('region', { name: 'Integrations' });
    await expect(en).toContainText('off until the penningmeester switches it on');
    await expect(en.getByRole('link', { name: 'Manual' })).toHaveAttribute(
        'href',
        'https://docs.opencash.nl/en/manual/mcp-connection',
    );
});

test('a legal text points its relative links at the repository and names its language', async ({ page }) => {
    await page.goto('/juridisch/privacyverklaring');
    await expect(page.getByRole('link', { name: 'belangenafweging' })).toHaveAttribute(
        'href',
        'https://github.com/OpenHospi/OpenCash/blob/main/docs/legal/belangenafweging.md',
    );

    await page.goto('/juridisch/kwetsbaarheid-melden');
    await expect(page.locator('article')).toHaveAttribute('lang', 'en');
    await expect(page.getByText('Deze tekst is er alleen in het Engels.')).toBeVisible();
});

test('the title and the text follow a language switch without a reload', async ({ page }, testInfo) => {
    await page.goto('/juridisch/privacyverklaring');
    await chooseLanguage(page, 'English');
    await expect(page).toHaveTitle('Privacy statement - OpenCash');
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('OpenCash privacy statement');
    await expectNoAxeViolations(page);

    await page.goto('/juridisch/verwerkersovereenkomst');
    await expect(page.getByText('This text is only available in Dutch.')).toBeVisible();
    await expect(page.locator('article')).toHaveAttribute('lang', 'nl');
    await expectNoAxeViolations(page);

    await page.goto('/functies');
    await expect(page).toHaveTitle('Features - OpenCash');
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('Features');
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'site-functies-en');
});

test('security.txt, the sitemap and robots.txt are served', async ({ request }) => {
    const security = await request.get('/.well-known/security.txt');
    expect(security.headers()['content-type']).toBe('text/plain; charset=utf-8');
    expect(await security.text()).toContain('Contact: https://github.com/OpenHospi/OpenCash/security/advisories/new');

    const sitemap = await request.get('/sitemap.xml');
    expect(await sitemap.text()).toContain('/juridisch/kwetsbaarheid-melden</loc>');
    expect(await (await request.get('/robots.txt')).text()).toContain('Sitemap: ');
});
