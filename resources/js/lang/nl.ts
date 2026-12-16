// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

const nl = {
    welcome: {
        tagline: 'Gratis boekhouding voor verenigingen.',
        motto: 'Voor studenten, door studenten.',
    },
    language: {
        other: 'en',
        switch: 'English',
    },
    error: {
        title: (status: number) => `Fout ${status}`,
        byStatus: {
            403: 'Je hebt geen toegang tot deze pagina.',
            404: 'Deze pagina bestaat niet. Controleer het adres.',
            429: 'Te veel verzoeken. Wacht een minuut en probeer het opnieuw.',
            500: 'De server kon deze pagina niet maken. Probeer het over een paar minuten opnieuw.',
            503: 'OpenCash is even niet bereikbaar. Probeer het over een paar minuten opnieuw.',
        },
        other: 'Deze pagina kan niet worden getoond.',
    },
    validation: {
        language: 'Kies Nederlands of English.',
        email: 'Vul je e-mailadres in, zoals naam@voorbeeld.nl.',
        passkey: 'Deze passkey werd niet geaccepteerd. Probeer het opnieuw.',
    },
    layout: {
        skip: 'Naar de inhoud',
        navigation: 'Hoofdmenu',
        toggle: 'Menu in- of uitklappen',
        close: 'Sluiten',
    },
    navigation: {
        overzicht: 'Overzicht',
        boekingen: 'Boekingen',
        grootboek: 'Grootboek',
        kostenplaatsen: 'Kostenplaatsen',
        rekeningschema: 'Rekeningschema',
        boekjaren: 'Boekjaren',
    },
    amount: {
        invalid: 'Vul een bedrag in euro in, zoals 12,50 of 1.250,00.',
    },
    signIn: {
        title: 'Inloggen',
        email: 'E-mailadres',
        continue: 'Verder',
    },
    passkey: {
        title: 'Inloggen met je passkey',
        vereniging: (name: string) => `Log in bij ${name}.`,
        retry: 'Opnieuw proberen',
        other: 'Ander e-mailadres',
        unsupported: 'Deze browser kan geen passkeys gebruiken. Open deze pagina in een recente browser.',
        cancelled: 'Het inloggen is afgebroken.',
    },
    enrol: {
        title: 'Maak je passkey aan',
        description: (name: string) => `Voor ${name}.`,
        button: 'Passkey aanmaken',
        cancelled: 'Het aanmaken is afgebroken.',
    },
    recoveryCodes: {
        title: 'Bewaar je herstelcodes',
        list: 'Herstelcodes',
        download: 'Downloaden',
        downloaded: 'Gedownload.',
        copy: 'Kopiëren',
        copied: 'Gekopieerd.',
        copyFailed: 'Kopiëren lukte niet. Download de codes.',
        why: 'Zonder passkey en zonder deze codes kom je alleen weer binnen met een nieuwe uitnodiging van het bestuur.',
        next: 'Verder naar OpenCash',
        fileName: (date: string) => `opencash-herstelcodes-${date}.txt`,
        fileTitle: 'OpenCash herstelcodes',
        fileVereniging: 'Vereniging',
        fileDate: 'Datum',
        fileUse: 'Elke code werkt één keer.',
    },
    session: {
        signOut: 'Uitloggen',
        endAll: 'Overal uitloggen',
    },
    home: {
        welcome: (name: string) => `Welkom, ${name}.`,
        signedIn: 'Je bent ingelogd. Het overzicht van je boekhouding komt hier.',
    },
    combobox: {
        show: 'Lijst tonen',
        clear: 'Wissen',
    },
    date: {
        pick: 'Kies een datum',
    },
    account: {
        empty: 'Geen rekening gevonden',
        rubrieken: {
            0: 'Vaste activa en eigen vermogen',
            1: 'Liquide middelen, vorderingen en schulden',
            2: 'Tussenrekeningen',
            3: 'Voorraad',
            4: 'Kosten',
            7: 'Inkoopwaarde',
            8: 'Opbrengsten',
            9: 'Financiële baten en lasten',
        },
        placeholder: 'Zoek op nummer of naam',
    },
};

/** Describes every message of the interface; each language provides all of them. */
export type Messages = typeof nl;

export default nl;
