// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readdirSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import path from 'node:path';

import en from '../../resources/js/lang/en';
import type { Messages } from '../../resources/js/lang/nl';
import nl from '../../resources/js/lang/nl';

import { type Browser, expect, type Locator, type Page, test, type TestInfo } from './test';

import { iban, statement } from './camt';
import { chooseLanguage } from './language-menu';
import { invoice } from './pdf';
import { fixtureReceipt } from './receipt';
import { answered, authenticator, invite, seedCast } from './session';

/**
 * Records the instruction videos of the Handleiding (docs-site/handleiding/, Dutch UI) and the manual
 * (docs-site/en/manual/, English UI) to docs-site/public/videos/<nl|en>/<name>.webm, each with a
 * WebVTT caption track <name>.vtt in its language. Each video starts from a new vereniging the
 * console command makes, set up out of view. It runs only when OPENCASH_MANUAL_VIDEOS is set
 * (`npm run videos:manual`) and encodes with the ffmpeg Playwright installs beside Chromium, or the
 * one FFMPEG names.
 */

const desktop = { width: 1440, height: 900 };
const folder = path.join(import.meta.dirname, '../../docs-site/public/videos');

type Language = { code: 'nl' | 'en'; name: 'Nederlands' | 'English'; m: Messages };
const languages: Language[] = [
    { code: 'nl', name: 'Nederlands', m: nl },
    { code: 'en', name: 'English', m: en },
];

/** A caption in both languages; the video of each language takes its own. */
type Text = { nl: string; en: string };

/** Drives the recorded page at a pace a reader can follow, with a cursor, and notes the captions. */
class Take {
    readonly cues: { at: number; text: string }[] = [];
    constructor(
        readonly page: Page,
        readonly language: Language,
        private readonly started: number,
    ) {}

    get m() {
        return this.language.m;
    }

    now() {
        return Date.now() - this.started;
    }

    async say(text: Text) {
        const caption = text[this.language.code];
        this.cues.push({ at: this.now(), text: caption });
        // About 15 characters a second, the reading speed subtitlers plan for.
        await this.page.waitForTimeout(Math.max(1500, caption.length * 65));
    }

    async rest(ms = 900) {
        await this.page.waitForTimeout(ms);
    }

    /** Moves the cursor to `target` in small steps, so the viewer sees where the click lands. */
    async point(target: Locator) {
        await target.scrollIntoViewIfNeeded();
        const box = await target.boundingBox();
        if (!box) throw new Error('the target has no box to point at');
        await this.page.mouse.move(box.x + box.width / 2, box.y + box.height / 2, { steps: 20 });
        await this.rest(300);
    }

    async click(target: Locator) {
        await this.point(target);
        await target.click();
        await this.rest();
    }

    /** Clicks a link or button that visits a page, and waits for the server's answer. */
    async visit(target: Locator) {
        await this.point(target);
        const answer = answered(this.page);
        await target.click();
        await answer;
        await this.rest();
    }

    async type(target: Locator, text: string) {
        await this.point(target);
        await target.click();
        await target.pressSequentially(text, { delay: 70 });
        await this.rest(500);
    }

    /** Types into a combobox and picks the option that matches `option`. */
    async pick(target: Locator, text: string, option: RegExp) {
        await this.type(target, text);
        await this.click(this.page.getByRole('option', { name: option }).first());
    }
}

/** A video: what is set up out of view, where it starts, and what it shows. */
type Video = {
    name: string;
    setup: (browser: Browser, testInfo: TestInfo, language: Language) => Promise<Page>;
    start: string;
    show: (take: Take) => Promise<void>;
};

/**
 * Signs in through an invitation in a context of its own, out of view: the penningmeester of a new
 * vereniging, or whoever `link` invites. The session cookie carries over to the recorded context.
 */
async function signedIn(browser: Browser, testInfo: TestInfo, language: Language, link?: string) {
    const context = await browser.newContext({ viewport: desktop, colorScheme: 'light' });
    const page = await context.newPage();
    await page.goto('/sign-in');
    if (language.code === 'en') await chooseLanguage(page, 'English');
    await authenticator(page, { transport: 'internal' });
    await page.goto(link ?? invite(testInfo).link);
    await page.getByRole('button', { name: language.m.enrol.button }).click();
    const downloading = page.waitForEvent('download');
    await page.getByRole('button', { name: language.m.recoveryCodes.download }).click();
    await downloading;
    const home = answered(page, '/home');
    await page.getByRole('button', { name: language.m.recoveryCodes.next }).click();
    await home;
    return page;
}

/** Registers a bank account of the vereniging on Instellingen, Bankrekeningen. */
async function bankAccount(page: Page, m: Messages, account: string) {
    await page.goto('/settings/bankrekeningen');
    await page.getByRole('button', { name: m.bankrekeningen.add }).click();
    const dialog = page.getByRole('dialog');
    await dialog.getByRole('combobox', { name: m.bankrekeningen.ledger }).fill('1100');
    await page.getByRole('option', { name: /1100/ }).click();
    await dialog.getByLabel(m.bankrekeningen.iban).fill(account);
    await dialog.getByRole('checkbox', { name: m.bankrekeningen.own }).click();
    const saved = answered(page);
    await dialog.getByRole('button', { name: m.bankrekeningen.add }).click();
    await saved;
    await expect(dialog).toHaveCount(0);
}

/** The description of the synthetic declaratie. */
const claim: Text = { nl: 'Boodschappen borrel', en: 'Drinks groceries' };

/** The Dutch or the English of a synthetic value, by the language of the take. */
function inLanguage(take: Take, dutch: string, english: string) {
    return take.language.code === 'nl' ? dutch : english;
}

/** A date `days` before today in Amsterdam, as yyyy-mm-dd. */
function daysAgo(days: number) {
    return new Date(Date.now() - days * 86_400_000).toLocaleDateString('sv-SE', { timeZone: 'Europe/Amsterdam' });
}

const videos: Video[] = [
    {
        name: 'afschrift-verwerken',
        setup: async (browser, testInfo, language) => {
            const page = await signedIn(browser, testInfo, language);
            await bankAccount(page, language.m, iban(1));
            return page;
        },
        start: '/te-verwerken',
        show: async (take) => {
            const { page, m } = take;
            await take.say({
                nl: 'Download het afschrift in het formaat camt.053 bij je bank.',
                en: 'Download the statement from your bank in the camt.053 format.',
            });
            await take.say({
                nl: 'Kies op Te verwerken Afschrift uploaden en kies het bestand.',
                en: 'On To process, choose Upload statement and pick the file.',
            });
            await take.click(page.getByRole('button', { name: m.teVerwerken.upload }));
            const dialog = page.getByRole('dialog');
            await take.point(dialog.getByLabel(m.common.file));
            await dialog.getByLabel(m.common.file).setInputFiles({
                name: 'afschrift.xml',
                mimeType: 'application/xml',
                buffer: Buffer.from(statement(iban(1), '2026-10-01', 0)),
            });
            await take.rest();
            await take.visit(dialog.getByRole('button', { name: m.teVerwerken.upload }));
            await expect(page.getByText('Synthetische Drukkerij')).toBeVisible();
            await take.say({
                nl: 'Elke bankregel wacht hier tot je hem boekt.',
                en: 'Each bank line waits here until you book it.',
            });

            await take.click(page.getByRole('button', { name: `${m.teVerwerken.process}: Synthetisch Lid` }));
            const book = page.getByRole('dialog');
            await take.say({
                nl: 'Kies de tegenrekening: hier de contributie.',
                en: 'Choose the contra account: here the membership fees.',
            });
            await take.pick(book.getByRole('combobox', { name: m.teVerwerken.account }), '8000', /8000/);
            await take.visit(book.getByRole('button', { name: m.teVerwerken.book }));
            await expect(page.getByText('Synthetisch Lid')).toHaveCount(0);

            await take.click(page.getByRole('button', { name: `${m.teVerwerken.process}: Synthetische Drukkerij` }));
            await take.say({
                nl: 'Een rekening van een leverancier gaat via crediteuren, met de relatie erbij.',
                en: 'A supplier invoice goes to the creditors account, with the supplier as its relation.',
            });
            await take.pick(book.getByRole('combobox', { name: m.teVerwerken.account }), '1400', /1400/);
            await take.pick(
                book.getByRole('combobox', { name: m.newBooking.relatie }),
                'Synthetische',
                new RegExp(m.teVerwerken.newRelatie('Synthetische Drukkerij')),
            );
            await take.visit(book.getByRole('button', { name: m.teVerwerken.book }));
            await expect(page.getByText('Synthetische Drukkerij')).toHaveCount(0);
            await take.say({
                nl: 'Alles verwerkt: het saldo van de bank en het grootboek sluiten aan.',
                en: 'All processed: the bank balance and the ledger balance agree.',
            });
        },
    },
    {
        name: 'declaratie-beoordelen',
        setup: async (browser, testInfo, language) => {
            const { m } = language;
            const { invitations } = seedCast();
            const link = (role: string) => invitations.find((invitation) => invitation.role === role)?.link;
            const lid = await signedIn(browser, testInfo, language, link('lid'));
            await lid.goto('/declaraties');
            await lid.getByRole('button', { name: m.declaraties.new }).click();
            const dialog = lid.getByRole('dialog');
            await dialog.getByLabel(m.declaraties.receipt).setInputFiles({
                name: 'bon.png',
                mimeType: 'image/png',
                buffer: await fixtureReceipt(lid, 'supermarkt'),
            });
            await dialog.getByLabel(m.declaraties.date).fill(daysAgo(3));
            await dialog.getByRole('textbox', { name: new RegExp(m.declaraties.amount) }).fill('34,95');
            await dialog.getByLabel(m.common.description).fill(claim[language.code]);
            await dialog.getByLabel(m.declaraties.iban).fill(iban(7));
            await dialog.getByLabel(m.declaraties.holder).fill('Synthetisch Lid');
            const submitted = answered(lid);
            await dialog.getByRole('button', { name: m.declaraties.submit }).click();
            await submitted;
            await lid.context().close();

            const page = await signedIn(browser, testInfo, language, link('penningmeester'));
            await bankAccount(page, m, iban(1, 'ABNA'));
            await page.goto('/home');
            return page;
        },
        start: '/home',
        show: async (take) => {
            const { page, m } = take;
            await take.say({
                nl: 'Een lid heeft een declaratie ingediend. Open Beoordelen.',
                en: 'A member handed in an expense claim. Open Review.',
            });
            await take.visit(page.getByRole('link', { name: new RegExp(`^${m.navigation.beoordelen}`) }));
            await take.say({
                nl: 'Controleer de bon, het bedrag en het IBAN. Kies Goedkeuren.',
                en: 'Check the receipt, the amount and the IBAN. Choose Approve.',
            });
            await take.click(page.getByRole('button', { name: m.declaraties.approve, exact: true }));
            const form = page.getByRole('form', { name: m.declaraties.approveTitle });
            await take.say({
                nl: 'Kies de soort, de rekening en de kostenplaats.',
                en: 'Choose the kind, the account and the cost centre.',
            });
            await take.click(form.getByRole('radio', { name: m.declaraties.kinds.aankoop }));
            await take.pick(
                form.getByRole('combobox', { name: new RegExp(`^${m.newBooking.account}`) }),
                '4010',
                /4010/,
            );
            await take.click(form.getByRole('combobox', { name: m.common.kostenplaats }));
            await take.click(page.getByRole('option', { name: /100/ }));
            await take.visit(form.getByRole('button', { name: m.declaraties.book, exact: true }));
            await expect(page.getByText(m.declaraties.emptyQueue)).toBeVisible();
            await take.say({
                nl: 'Goedgekeurd en geboekt. Betaal het lid uit via Uitbetalen.',
                en: 'Approved and booked. Pay the member on Pay out.',
            });
            await take.visit(page.getByRole('link', { name: new RegExp(`^${m.navigation.uitbetalen}`) }));
            await take.click(page.getByRole('checkbox', { name: m.declaraties.choose(claim[take.language.code]) }));
            await take.say({
                nl: 'Download het SEPA-bestand en upload het bij je bank.',
                en: 'Download the SEPA file and upload it at your bank.',
            });
            const downloading = page.waitForEvent('download');
            await take.visit(page.getByRole('button', { name: m.declaraties.makeFile }));
            await downloading;
            await take.say({
                nl: 'Het bankafschrift sluit de declaratie daarna af in Te verwerken.',
                en: 'The bank statement then closes the claim in To process.',
            });
        },
    },
    {
        name: 'boeken-vanuit-document',
        setup: (browser, testInfo, language) => signedIn(browser, testInfo, language),
        start: '/documenten',
        show: async (take) => {
            const { page, m } = take;
            const file = inLanguage(take, 'factuur-zaalhuur.pdf', 'invoice-hall-rent.pdf');
            await take.say({
                nl: 'Upload de factuur of bon op Documenten.',
                en: 'Upload the invoice or receipt on Documents.',
            });
            await take.click(page.getByRole('button', { name: m.documenten.upload }));
            const upload = page.getByRole('dialog');
            await upload.getByLabel(m.documenten.files).setInputFiles({
                name: file,
                mimeType: 'application/pdf',
                buffer: invoice(inLanguage(take, 'Factuur zaalhuur 600,00', 'Invoice hall rent 600.00')),
            });
            await take.say({
                nl: 'Vul het bedrag en de datum van het document in.',
                en: 'Fill in the amount and the date on the document.',
            });
            await take.type(upload.getByRole('textbox', { name: m.documenten.amount }), '600');
            await upload.getByLabel(m.documenten.date).fill(daysAgo(5));
            await take.visit(upload.getByRole('button', { name: m.documenten.upload }));
            await expect(upload).toBeHidden();
            await take.say({
                nl: 'Kies bij het document Boeken vanuit document.',
                en: 'On the document, choose Book from document.',
            });
            await take.click(page.getByRole('button', { name: m.common.actionsFor(file) }));
            await take.visit(page.getByRole('menuitem', { name: m.newBooking.fromDocument }));
            await take.say({
                nl: 'Datum en bedrag staan er al. Kies de categorie en schrijf een omschrijving.',
                en: 'The date and the amount are filled in. Choose the category and write a description.',
            });
            await take.pick(
                page.getByRole('combobox', { name: new RegExp(m.newBooking.category) }).first(),
                '4010',
                /4010/,
            );
            await take.type(page.getByLabel(m.common.description), inLanguage(take, 'Zaalhuur', 'Hall rent'));
            await take.visit(page.getByRole('button', { name: m.newBooking.book, exact: true }));
            await take.say({
                nl: 'De boeking staat in Boekingen, met het document erbij.',
                en: 'The entry is in Entries, with the document beside it.',
            });
            await take.visit(page.getByRole('row').filter({ hasText: inLanguage(take, 'Zaalhuur', 'Hall rent') }));
            await take.rest(2000);
        },
    },
    {
        name: 'jaarafsluiting',
        setup: (browser, testInfo, language) => signedIn(browser, testInfo, language),
        start: '/jaarafsluiting',
        show: async (take) => {
            const { page, m } = take;
            await take.say({
                nl: 'Jaarafsluiting toont wat er voor het einde van het boekjaar nog open staat.',
                en: 'Year end shows what is still open before the year ends.',
            });
            await take.say({
                nl: 'Vink een punt af als het gedaan is, zoals de overlopende posten.',
                en: 'Tick a point once it is done, such as the accruals.',
            });
            const point = page.getByRole('checkbox', { name: m.jaarstukken.checks.overlopend });
            await take.point(point);
            const ticked = answered(page);
            await point.click();
            await ticked;
            await take.rest();
            await take.say({
                nl: 'Lees de grondslagen na en pas ze aan als dat nodig is.',
                en: 'Read the accounting policies and change them where needed.',
            });
            await take.point(page.getByRole('button', { name: m.jaarafsluiting.grondslagenEdit }));
            await take.rest();
            await take.say({
                nl: 'Is alles gedaan, kies dan Boekjaar afsluiten.',
                en: 'When everything is done, choose Close financial year.',
            });
            await take.click(page.getByRole('button', { name: m.jaarafsluiting.close }));
            const close = page.getByRole('alertdialog');
            await take.say({
                nl: 'Staat er nog iets open, dan vraagt OpenCash waarom je toch afsluit.',
                en: 'If something is still open, OpenCash asks why you close anyway.',
            });
            await take.type(
                close.getByRole('textbox'),
                inLanguage(
                    take,
                    'De kascommissie telt de kas in januari',
                    'The audit committee counts the cash in January',
                ),
            );
            await take.visit(close.getByRole('button', { name: m.jaarafsluiting.close }));
            await expect(page.getByText(m.jaarafsluiting.closed)).toBeVisible();
            await take.say({
                nl: 'Het boekjaar is afgesloten en neemt geen nieuwe boekingen aan.',
                en: 'The financial year is closed and takes no new entries.',
            });
        },
    },
];

/** Encodes the recording from `from` ms on as VP9 at a quality that keeps text sharp and the file small. */
function encode(raw: string, from: number, out: string) {
    const ffmpeg = process.env.FFMPEG ?? playwrightFfmpeg();
    const run = spawnSync(
        ffmpeg,
        [
            '-y',
            '-loglevel',
            'error',
            '-ss',
            (from / 1e3).toFixed(3),
            '-i',
            raw,
            '-an',
            '-map_metadata',
            '-1',
            '-c:v',
            'libvpx-vp9',
            '-b:v',
            '0',
            '-crf',
            '40',
            '-deadline',
            'good',
            '-cpu-used',
            '2',
            '-row-mt',
            '1',
            out,
        ],
        { encoding: 'utf8' },
    );
    expect(run.status, run.stderr).toBe(0);
}

/** The ffmpeg `npx playwright install chromium` puts in the browsers folder. */
function playwrightFfmpeg() {
    const cache =
        process.env.PLAYWRIGHT_BROWSERS_PATH ??
        {
            darwin: path.join(homedir(), 'Library/Caches/ms-playwright'),
            win32: path.join(process.env.LOCALAPPDATA ?? '', 'ms-playwright'),
        }[process.platform as string] ??
        path.join(homedir(), '.cache/ms-playwright');
    const dir = readdirSync(cache).find((name) => name.startsWith('ffmpeg-'));
    const binary = dir && readdirSync(path.join(cache, dir)).find((name) => name.startsWith('ffmpeg-'));
    if (!dir || !binary) throw new Error(`no ffmpeg in ${cache}; run npx playwright install chromium or set FFMPEG`);
    return path.join(cache, dir, binary);
}

function timestamp(ms: number) {
    const date = new Date(Math.max(0, ms));
    return date.toISOString().slice(11, 23);
}

/** The captions as WebVTT, each cue shown until the next one starts. */
function webvtt(cues: { at: number; text: string }[], end: number) {
    const blocks = cues.map((cue, i) => `${timestamp(cue.at)} --> ${timestamp(cues[i + 1]?.at ?? end)}\n${cue.text}`);
    return `WEBVTT\n\n${blocks.join('\n\n')}\n`;
}

/**
 * Turns every CSS transition off, as the manual screenshots do, and draws a cursor, which a
 * recording does not show by itself.
 */
function stage() {
    addEventListener('DOMContentLoaded', () => {
        const style = document.createElement('style');
        style.textContent =
            '*, *::before, *::after { transition: none !important; }' +
            '#video-cursor { position: fixed; left: 0; top: 0; z-index: 2147483647; pointer-events: none;' +
            ' width: 22px; height: 22px; margin: -11px 0 0 -11px; border-radius: 50%;' +
            ' border: 2px solid #1838f0; background: rgb(24 56 240 / 0.25); transform: translate(-50px, -50px); }' +
            '#video-cursor[data-down] { background: rgb(255 107 74 / 0.6); }';
        document.head.append(style);
        const cursor = document.createElement('div');
        cursor.id = 'video-cursor';
        cursor.setAttribute('aria-hidden', 'true');
        document.body.append(cursor);
        const at = (event: MouseEvent) =>
            (cursor.style.transform = `translate(${event.clientX}px, ${event.clientY}px)`);
        addEventListener('mousemove', at, true);
        addEventListener('mousedown', () => cursor.setAttribute('data-down', ''), true);
        addEventListener('mouseup', () => cursor.removeAttribute('data-down'), true);
    });
}

test.skip(!process.env.OPENCASH_MANUAL_VIDEOS, 'records the manual videos only when asked');

for (const language of languages) {
    for (const video of videos) {
        test(`the manual video ${video.name} in ${language.name}`, async ({ browser }, testInfo) => {
            test.skip(testInfo.project.name !== 'light', 'the manual shows the light theme');
            test.setTimeout(300_000);
            const setup = await video.setup(browser, testInfo, language);
            const storageState = await setup.context().storageState();
            await setup.context().close();

            const raw = testInfo.outputPath('raw');
            const context = await browser.newContext({
                viewport: desktop,
                colorScheme: 'light',
                storageState,
                recordVideo: { dir: raw, size: desktop },
            });
            await context.addInitScript(stage);
            const page = await context.newPage();
            const take = new Take(page, language, Date.now());
            await page.goto(video.start);
            await expect(page.locator('h1').first()).toBeVisible();
            await page.waitForLoadState('networkidle');
            await page.mouse.move(desktop.width / 2, desktop.height / 2);
            const from = take.now();
            await video.show(take);
            await take.rest(1500);
            const end = take.now();
            await context.close();

            mkdirSync(path.join(folder, language.code), { recursive: true });
            const recorded = await page.video()?.path();
            if (!recorded || !existsSync(recorded)) throw new Error('the context recorded no video');
            encode(recorded, from, path.join(folder, language.code, `${video.name}.webm`));
            writeFileSync(
                path.join(folder, language.code, `${video.name}.vtt`),
                webvtt(
                    take.cues.map((cue) => ({ ...cue, at: cue.at - from })),
                    end - from,
                ),
            );
        });
    }
}
