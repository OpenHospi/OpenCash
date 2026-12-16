// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { BanknoteIcon, CircleCheckIcon, CircleXIcon, ClockIcon } from 'lucide-react';

import { Badge } from '@/components/ui/badge';
import { useMessages } from '@/lang';
import type { Messages } from '@/lang/nl';

/** Names where a declaratie stands: ingediend, goedgekeurd, afgewezen or uitbetaald. */
export type DeclaratieStatus = keyof Messages['declaraties']['status'];

const icons = {
    ingediend: ClockIcon,
    goedgekeurd: CircleCheckIcon,
    afgewezen: CircleXIcon,
    uitbetaald: BanknoteIcon,
};

/** Shows a declaratie's status as an icon and a word, never by colour alone. */
export function StatusBadge({ status }: { status: DeclaratieStatus }) {
    const t = useMessages();
    const Icon = icons[status];
    return (
        <Badge variant={status === 'ingediend' ? 'outline' : 'secondary'}>
            <Icon />
            {t.declaraties.status[status]}
        </Badge>
    );
}
