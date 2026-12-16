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
        email: 'Enter your e-mail address, such as name@example.org.',
        passkey: 'This passkey was not accepted. Try again.',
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
    passkey: {
        title: 'Sign in with your passkey',
        vereniging: (name: string) => `Sign in to ${name}.`,
        anyVereniging: 'Sign in to your vereniging.',
        description: 'Use the passkey on this device, on your phone (scan the QR code) or on a security key.',
        button: 'Sign in with passkey',
        other: 'Another e-mail address',
        unsupported: 'This browser cannot use passkeys. Open this page in a recent browser.',
        cancelled: 'Signing in was cancelled. Try again.',
    },
    enrol: {
        title: 'Create your passkey',
        description: (name: string) =>
            `Your e-mail address is confirmed. Create a passkey, and you sign in to ${name} with it from now on.`,
        hint: 'A passkey uses the unlock of your device: your fingerprint, your face or your PIN. You need no password.',
        button: 'Create passkey',
        cancelled: 'Creating the passkey was cancelled. Try again.',
    },
    recoveryCodes: {
        title: 'Keep your recovery codes',
        description:
            'If you lose your passkey, a recovery code lets you back in. Each code works once. You see them only now: keep them somewhere safe.',
        list: 'Recovery codes',
        download: 'Download',
        downloaded: 'The codes are downloaded. You can continue.',
        copy: 'Copy',
        copied: 'The codes are copied. You can continue.',
        copyFailed: 'Copying did not work. Download the codes.',
        why: 'Without a passkey and without these codes, only a new invitation from the board gets you back in.',
        next: 'Continue to OpenCash',
        fileName: (date: string) => `opencash-recovery-codes-${date}.txt`,
        fileTitle: 'OpenCash recovery codes',
        fileVereniging: 'Vereniging',
        fileDate: 'Date',
        fileUse: 'Each code works once.',
    },
    session: {
        signOut: 'Sign out',
        endAll: 'Sign out everywhere',
    },
    home: {
        welcome: (name: string) => `Welcome, ${name}.`,
        signedIn: 'You are signed in. The overview of your books comes here.',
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
