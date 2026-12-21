// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { useMessages } from '@/lang';

/**
 * The sections of the vereniging's settings in their groups, in the order of the side nav. Who may
 * not view Gebruikers en rollen (the kascommissie) sees Kostenplaatsen and Begroting only.
 */
export function useVerenigingSections(canViewUsers = true) {
    const { sections, groups } = useMessages().settings.vereniging;
    const all = [
        { group: groups.vereniging, href: '/settings/vereniging', label: sections.vereniging, staff: true },
        { group: groups.vereniging, href: '/settings/boekjaren', label: sections.boekjaren, staff: true },
        { group: groups.vereniging, href: '/settings/btw', label: sections.btw, staff: true },
        { group: groups.vereniging, href: '/settings/export', label: sections.export, staff: true },
        { group: groups.boekhouding, href: '/settings/rekeningschema', label: sections.rekeningschema, staff: true },
        { group: groups.boekhouding, href: '/settings/kostenplaatsen', label: sections.kostenplaatsen, staff: false },
        { group: groups.boekhouding, href: '/settings/begroting', label: sections.begroting, staff: false },
        { group: groups.boekhouding, href: '/settings/bankrekeningen', label: sections.rekeningen, staff: true },
        { group: groups.boekhouding, href: '/settings/declaraties', label: sections.declaraties, staff: true },
        { group: groups.toegang, href: '/settings/users', label: sections.gebruikers, staff: true },
        { group: groups.toegang, href: '/settings/sign-in', label: sections.inloggen, staff: true },
        { group: groups.toegang, href: '/settings/koppelingen', label: sections.koppelingen, staff: true },
    ];

    return all
        .filter((section) => canViewUsers || !section.staff)
        .map((section) => ({ group: section.group, href: section.href, label: section.label }));
}
