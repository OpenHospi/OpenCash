// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import type { Locale } from '@/lang';

declare module '@inertiajs/core' {
    export interface InertiaConfig {
        sharedPageProps: {
            locale: Locale;
            /** Whole seconds until the sign-in ends if the session stays idle; `null` for a guest. */
            sessionEndsIn: number | null;
        };
    }
}
