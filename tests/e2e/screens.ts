// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

/** One screen of the design preview: its slug for a screenshot name and its fixture path. */
export interface Screen {
    slug: string;
    path: string;
}

const roles = ['aspirant', 'bestuur', 'declaratieIndiener', 'kascommissie'];

/** Every fixture screen with each state, role and banner the handlers know. */
export const screens: Screen[] = [
    { slug: 'overzicht', path: '/_fixtures/home' },
    { slug: 'overzicht-leeg', path: '/_fixtures/home?state=empty' },
    ...roles.map((role) => ({ slug: `overzicht-${role}`, path: `/_fixtures/home?role=${role}` })),
    ...['pending', 'readonly', 'dormant', 'leaving'].map((banner) => ({
        slug: `banner-${banner}`,
        path: `/_fixtures/home?banner=${banner}`,
    })),
    { slug: 'boekingen', path: '/_fixtures/boekingen' },
    { slug: 'boekingen-leeg', path: '/_fixtures/boekingen?state=empty' },
    { slug: 'boekingen-zoeken', path: '/_fixtures/boekingen?zoek=drukwerk&verberg=1' },
    { slug: 'concepten', path: '/_fixtures/boekingen/concepten' },
    { slug: 'boeking', path: '/_fixtures/boekingen/2026-0021' },
    { slug: 'boeking-correctie', path: '/_fixtures/boekingen/2026-0025' },
    { slug: 'boeking-tegenboeking', path: '/_fixtures/boekingen/2026-0024' },
    { slug: 'boeking-memoriaal', path: '/_fixtures/boekingen/2026-0023' },
    ...['uit', 'in', 'overboeking', 'memoriaal'].map((soort) => ({
        slug: `nieuwe-boeking-${soort}`,
        path: `/_fixtures/boekingen/nieuw?soort=${soort}`,
    })),
    { slug: 'nieuwe-boeking-gesloten', path: '/_fixtures/boekingen/nieuw?soort=uit&state=closed' },
    { slug: 'nieuwe-boeking-correctie', path: '/_fixtures/boekingen/nieuw?correctie=2026-0021' },
    { slug: 'nieuwe-boeking-concept', path: '/_fixtures/boekingen/nieuw?concept=c1' },
    { slug: 'nieuwe-boeking-document', path: '/_fixtures/boekingen/nieuw?soort=uit&document=d1' },
    { slug: 'nieuwe-boeking-gesplitst', path: '/_fixtures/boekingen/nieuw?soort=uit&document=d1&state=split' },
    { slug: 'nieuwe-boeking-verschil', path: '/_fixtures/boekingen/nieuw?soort=uit&document=d1&state=verschil' },
    { slug: 'nieuwe-boeking-zonder-btw', path: '/_fixtures/boekingen/nieuw?soort=uit&btw=nee' },
    {
        slug: 'nieuwe-boeking-zonder-subkostenplaatsen',
        path: '/_fixtures/boekingen/nieuw?soort=uit&state=split&subkostenplaatsen=uit',
    },
    {
        slug: 'nieuwe-boeking-memoriaal-subkostenplaatsen',
        path: '/_fixtures/boekingen/nieuw?soort=memoriaal&state=split',
    },
    { slug: 'kostenplaats', path: '/_fixtures/kostenplaatsen/3' },
    { slug: 'kostenplaats-subkostenplaats', path: '/_fixtures/kostenplaatsen/5?subkostenplaats=Borrel+november' },
    { slug: 'kostenplaats-zonder-subkostenplaats', path: '/_fixtures/kostenplaatsen/5?subkostenplaats=zonder' },
    { slug: 'kostenplaats-zonder-subkostenplaatsen', path: '/_fixtures/kostenplaatsen/3?subkostenplaatsen=uit' },
    {
        slug: 'rapport-kostenplaatsen-zonder-subkostenplaatsen',
        path: '/_fixtures/rapporten/kostenplaatsen?subkostenplaatsen=uit',
    },
    { slug: 'instellingen-kostenplaatsen-bestuur', path: '/_fixtures/instellingen/kostenplaatsen?role=bestuur' },
    { slug: 'te-verwerken-aspirant', path: '/_fixtures/te-verwerken?role=aspirant' },
    { slug: 'beoordelen-aspirant', path: '/_fixtures/declaraties/beoordelen?role=aspirant' },
    { slug: 'instellingen-gebruikers-aspirant', path: '/_fixtures/instellingen/gebruikers?role=aspirant' },
    { slug: 'kostenplaats-inactief', path: '/_fixtures/kostenplaatsen/7' },
    { slug: 'rapport-btw-rubriek', path: '/_fixtures/rapporten/btw?tijdvak=2026+K3&rubriek=5b' },
    { slug: 'rapport-btw-leeg', path: '/_fixtures/rapporten/btw?tijdvak=2026+K4' },
    { slug: 'rekening', path: '/_fixtures/rekening' },
    { slug: 'rekening-bank', path: '/_fixtures/rekening?nummer=1100' },
    { slug: 'te-verwerken', path: '/_fixtures/te-verwerken' },
    { slug: 'documenten', path: '/_fixtures/documenten' },
    { slug: 'kas', path: '/_fixtures/kas' },
    { slug: 'vaste-activa', path: '/_fixtures/vaste-activa' },
    { slug: 'vaste-activa-lezen', path: '/_fixtures/vaste-activa?role=kascommissie' },
    { slug: 'boeking-activum', path: '/_fixtures/boekingen/2026-0026' },
    { slug: 'reserves', path: '/_fixtures/rapporten/reserves' },
    { slug: 'declaraties', path: '/_fixtures/declaraties' },
    { slug: 'declaraties-indiener', path: '/_fixtures/declaraties?role=declaratieIndiener' },
    { slug: 'declaraties-beoordelen', path: '/_fixtures/declaraties/beoordelen' },
    { slug: 'declaratie-ingediend', path: '/_fixtures/declaraties/19' },
    { slug: 'declaratie-ingediend-indiener', path: '/_fixtures/declaraties/19?role=declaratieIndiener' },
    { slug: 'declaratie-uitbetaald', path: '/_fixtures/declaraties/14' },
    { slug: 'declaratie-goedgekeurd', path: '/_fixtures/declaraties/17' },
    { slug: 'declaratie-afgewezen', path: '/_fixtures/declaraties/12' },
    { slug: 'betalingen-aan-personen', path: '/_fixtures/betalingen-aan-personen' },
    ...['grootboek', 'saldibalans', 'balans', 'resultaat', 'kostenplaatsen', 'btw'].map((report) => ({
        slug: `rapport-${report}`,
        path: `/_fixtures/rapporten/${report}`,
    })),
    { slug: 'rapport-kostenplaatsen-vergelijken', path: '/_fixtures/rapporten/kostenplaatsen?versie=vergelijken' },
    { slug: 'rapport-kostenplaatsen-herbegroting', path: '/_fixtures/rapporten/kostenplaatsen?versie=herbegroting' },
    { slug: 'rapport-saldibalans-debiteuren', path: '/_fixtures/rapporten/saldibalans?rekeningen=debiteuren' },
    { slug: 'beginbalans', path: '/_fixtures/beginbalans' },
    { slug: 'jaarafsluiting', path: '/_fixtures/jaarafsluiting' },
    ...[
        'vereniging',
        'gebruikers',
        'rekeningschema',
        'kostenplaatsen',
        'boekjaren',
        'btw',
        'rekeningen',
        'inloggen',
        'koppelingen',
        'bestuur',
        'export',
    ].map((section) => ({ slug: `instellingen-${section}`, path: `/_fixtures/instellingen/${section}` })),
    { slug: 'instellingen-koppelingen-mollie', path: '/_fixtures/instellingen/koppelingen?state=mollie' },
    { slug: 'instellingen-koppelingen-geen-sleutel', path: '/_fixtures/instellingen/koppelingen?state=geen-sleutel' },
    { slug: 'instellingen-export-bezig', path: '/_fixtures/instellingen/export?state=bezig' },
    { slug: 'instellingen-export-klaar', path: '/_fixtures/instellingen/export?state=klaar' },
    ...['profiel', 'passkeys', 'herstelcodes', 'weergave', 'sessies'].map((section) => ({
        slug: `account-${section}`,
        path: `/_fixtures/account/${section}`,
    })),
    ...[1, 2, 3, 4, 5, 6, 7, 8].map((step) => ({
        slug: `aanmelden-stap-${step}`,
        path: `/_fixtures/aanmelden?stap=${step}`,
    })),
    ...['fout', 'verlopen', 'geblokkeerd'].map((code) => ({
        slug: `aanmelden-code-${code}`,
        path: `/_fixtures/aanmelden?stap=2&code=${code}`,
    })),
    { slug: 'aanmelden-geen-kvk', path: '/_fixtures/aanmelden?stap=5&kvk=geen' },
    { slug: 'bestuur-neemt-over', path: '/_fixtures/overnemen' },
    { slug: 'admin', path: '/_fixtures/admin' },
    { slug: 'admin-bezwaren', path: '/_fixtures/admin?state=bezwaren' },
    { slug: 'onderdelen', path: '/_fixtures/components' },
];
