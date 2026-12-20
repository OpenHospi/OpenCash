// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

/** A Lucide icon by its component name; DocsHome.vue maps each to the component. */
export type Icon =
    | 'CalendarCheck'
    | 'ChartColumn'
    | 'KeyRound'
    | 'Landmark'
    | 'NotebookPen'
    | 'PiggyBank'
    | 'Plug'
    | 'ReceiptEuro'
    | 'Rocket';

/** The home page in each language. The build checks that every link lands on a page and heading. */
export interface Topic {
    icon: Icon;
    title: string;
    text: string;
    link: string;
}

export interface Home {
    heading: string;
    search: string;
    asked: string;
    topics: string;
    questions: { text: string; link: string }[];
    tiles: Topic[];
    technical: string;
    technicalLink: string;
}

export const home: Record<'nl' | 'en', Home> = {
    nl: {
        heading: 'Hoe kunnen we helpen?',
        search: 'Zoek in de handleiding',
        asked: 'Veelgevraagd',
        topics: 'Onderwerpen',
        questions: [
            { text: 'Ik ben mijn passkey kwijt', link: '/handleiding/inloggen#passkey-kwijt' },
            { text: 'Een declaratie indienen', link: '/handleiding/declaraties#een-declaratie-indienen' },
            { text: 'Een bankafschrift inlezen', link: '/handleiding/bank#een-afschrift-downloaden-en-uploaden' },
            { text: 'Overstappen van een ander pakket', link: '/handleiding/overstappen' },
            { text: 'Een nieuwe penningmeester', link: '/handleiding/gebruikers-en-rollen#een-nieuwe-penningmeester' },
            { text: 'Het boekjaar afsluiten', link: '/handleiding/jaarafsluiting#het-boekjaar-afsluiten' },
        ],
        tiles: [
            {
                icon: 'Rocket',
                title: 'Aan de slag',
                text: 'Je uitnodiging, passkey en herstelcodes',
                link: '/handleiding/aan-de-slag',
            },
            {
                icon: 'KeyRound',
                title: 'Inloggen',
                text: 'Passkeys en inloggen via je vereniging',
                link: '/handleiding/inloggen',
            },
            {
                icon: 'NotebookPen',
                title: 'Boeken',
                text: 'Geld in, geld uit en memoriaal',
                link: '/handleiding/boeken',
            },
            { icon: 'Landmark', title: 'Bank', text: 'Afschriften en Te verwerken', link: '/handleiding/bank' },
            {
                icon: 'ReceiptEuro',
                title: 'Declaraties',
                text: 'Indienen, beoordelen en uitbetalen',
                link: '/handleiding/declaraties',
            },
            {
                icon: 'PiggyBank',
                title: 'Begroting',
                text: 'Kostenplaatsen en budgetten',
                link: '/handleiding/begroting',
            },
            {
                icon: 'ChartColumn',
                title: 'Rapporten',
                text: 'Overzichten, btw en vpb',
                link: '/handleiding/rapporten',
            },
            {
                icon: 'CalendarCheck',
                title: 'Jaarafsluiting',
                text: 'Resultaat, reserves en jaarstukken',
                link: '/handleiding/jaarafsluiting',
            },
            { icon: 'Plug', title: 'Koppelingen', text: 'Ponto, Mollie en Congressus', link: '/handleiding/ponto' },
        ],
        technical: 'Technische documentatie voor ontwikkelaars',
        technicalLink: '/docs/ARCHITECTURE',
    },
    en: {
        heading: 'How can we help?',
        search: 'Search the manual',
        asked: 'Frequently asked',
        topics: 'Topics',
        questions: [
            { text: 'I lost my passkey', link: '/en/manual/signing-in#lost-your-passkey' },
            { text: 'Submit an expense claim', link: '/en/manual/expense-claims#submit-an-expense-claim' },
            { text: 'Upload a bank statement', link: '/en/manual/bank#download-and-upload-a-statement' },
            { text: 'Switch from another package', link: '/en/manual/switching' },
            { text: 'A new treasurer', link: '/en/manual/users-and-roles#a-new-treasurer' },
            { text: 'Close the financial year', link: '/en/manual/year-end#close-the-financial-year' },
        ],
        tiles: [
            {
                icon: 'Rocket',
                title: 'Getting started',
                text: 'Your invitation, passkey and recovery codes',
                link: '/en/manual/getting-started',
            },
            {
                icon: 'KeyRound',
                title: 'Signing in',
                text: 'Passkeys and signing in through your association',
                link: '/en/manual/signing-in',
            },
            {
                icon: 'NotebookPen',
                title: 'Booking',
                text: 'Money in, money out and journal entries',
                link: '/en/manual/booking',
            },
            { icon: 'Landmark', title: 'Bank', text: 'Statements and To process', link: '/en/manual/bank' },
            {
                icon: 'ReceiptEuro',
                title: 'Expense claims',
                text: 'Submit, review and pay out',
                link: '/en/manual/expense-claims',
            },
            { icon: 'PiggyBank', title: 'Budget', text: 'Cost centres and budgets', link: '/en/manual/budget' },
            { icon: 'ChartColumn', title: 'Reports', text: 'Overviews, btw and vpb', link: '/en/manual/reports' },
            {
                icon: 'CalendarCheck',
                title: 'Year end',
                text: 'Result, reserves and annual accounts',
                link: '/en/manual/year-end',
            },
            { icon: 'Plug', title: 'Integrations', text: 'Ponto, Mollie and Congressus', link: '/en/manual/ponto' },
        ],
        technical: 'Technical documentation for developers',
        technicalLink: '/docs/ARCHITECTURE',
    },
};
