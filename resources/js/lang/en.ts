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
};

export default en;
