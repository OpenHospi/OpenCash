// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import type { Membership } from '@/components/vereniging-switcher';
import type { Locale } from '@/lang';

declare module '@inertiajs/core' {
    export interface InertiaConfig {
        sharedPageProps: {
            locale: Locale;
            /** Whole seconds until the sign-in ends if the session stays idle; `null` for a guest. */
            sessionEndsIn: number | null;
            /** Where links to the public site and to the app start: empty on its own host. */
            hosts: { site: string; app: string };
            /** The response's Content-Security-Policy nonce, for an inline script rendered on the server. */
            cspNonce: string | null;
            /** The verenigingen where the signed-in address has an account that can sign in. */
            memberships?: Membership[];
        };
    }
}
