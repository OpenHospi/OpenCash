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
    },
};

/** Describes every message of the interface; each language provides all of them. */
export type Messages = typeof nl;

export default nl;
