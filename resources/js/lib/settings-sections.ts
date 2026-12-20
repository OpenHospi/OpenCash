// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { useMessages } from '@/lang';

/**
 * The sections of the vereniging's settings, in the order of the side nav. Who may not view
 * Gebruikers en rollen (the kascommissie) sees Kostenplaatsen and Begroting only.
 */
export function useVerenigingSections(canViewUsers = true) {
    const sections = useMessages().settings.vereniging.sections;
    const all = [
        { href: '/settings/vereniging', label: sections.vereniging, staff: true },
        { href: '/settings/users', label: sections.gebruikers, staff: true },
        { href: '/settings/kostenplaatsen', label: sections.kostenplaatsen, staff: false },
        { href: '/settings/begroting', label: sections.begroting, staff: false },
        { href: '/settings/declaraties', label: sections.declaraties, staff: true },
        { href: '/settings/rekeningschema', label: sections.rekeningschema, staff: true },
        { href: '/settings/boekjaren', label: sections.boekjaren, staff: true },
        { href: '/settings/bankrekeningen', label: sections.rekeningen, staff: true },
        { href: '/settings/btw', label: sections.btw, staff: true },
        { href: '/settings/sign-in', label: sections.inloggen, staff: true },
        { href: '/settings/koppelingen', label: sections.koppelingen, staff: true },
        { href: '/settings/logo', label: sections.logo, staff: true },
        { href: '/settings/export', label: sections.export, staff: true },
    ];

    return all.filter((section) => canViewUsers || !section.staff).map(({ href, label }) => ({ href, label }));
}
