// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import type { Messages } from './nl';

const en: Messages = {
    welcome: {
        tagline: 'Free bookkeeping for associations.',
        motto: 'By students, for students.',
    },
    language: {
        other: 'nl',
        switch: 'Nederlands',
    },
    error: {
        title: (status: number) => `Error ${status}`,
        byStatus: {
            403: 'You do not have access to this page.',
            404: 'This page does not exist. Check the address.',
            429: 'Too many requests. Wait a minute and try again.',
            500: 'The server could not build this page. Try again in a few minutes.',
            503: 'OpenCash is unavailable for a moment. Try again in a few minutes.',
        },
        other: 'This page cannot be shown.',
    },
    validation: {
        language: 'Choose Nederlands or English.',
    },
    layout: {
        skip: 'Skip to content',
        navigation: 'Main menu',
        toggle: 'Show or hide the menu',
        close: 'Close',
    },
    navigation: {
        overzicht: 'Overview',
        boekingen: 'Entries',
        grootboek: 'Ledger',
        commissies: 'Commissies',
        rekeningschema: 'Chart of accounts',
        boekjaren: 'Financial years',
    },
    amount: {
        invalid: 'Enter an amount in euros, such as 12.50 or 1,250.00.',
    },
    signIn: {
        title: 'Sign in',
        description: 'Sign in with the e-mail address you use at your vereniging.',
        email: 'E-mail address',
        continue: 'Continue',
    },
    combobox: {
        show: 'Show list',
        clear: 'Clear',
    },
    date: {
        pick: 'Pick a date',
    },
    account: {
        empty: 'No account found',
        rubrieken: {
            0: 'Fixed assets and equity',
            1: 'Cash, receivables and payables',
            2: 'Suspense accounts',
            3: 'Inventory',
            4: 'Expenses',
            7: 'Cost of sales',
            8: 'Revenue',
            9: 'Financial income and expenses',
        },
        placeholder: 'Search by number or name',
    },
};

export default en;
