// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import type { Locale } from '@/lang';

declare module '@inertiajs/core' {
    export interface InertiaConfig {
        sharedPageProps: {
            locale: Locale;
        };
    }
}
