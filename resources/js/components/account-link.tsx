// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { Link } from '@inertiajs/react';

import { Badge } from '@/components/ui/badge';
import { useMessages } from '@/lang';
import type { Messages } from '@/lang/nl';

/** Names an account's kind as the screens show it. */
export type AccountKind = keyof Messages['kinds'];

/**
 * Links an account by its name, with its number small in front, to the account's own page. With
 * `row`, a click anywhere on the table row opens it; a row that holds a form field leaves it off.
 */
export function AccountLink({ number, name, row = false }: { number: string; name: string; row?: boolean }) {
    const t = useMessages();
    return (
        <Link
            data-stretched={row ? 'row' : undefined}
            href={`/_fixtures/rekening?nummer=${number}`}
            className="underline-offset-4 hover:underline"
            aria-label={t.rapporten.openAccount(`${number} ${name}`)}
        >
            <span className="text-xs text-muted-foreground tabular-nums">{number}</span> {name}
        </Link>
    );
}

/** Shows an account's kind in plain words. */
export function KindBadge({ kind }: { kind: AccountKind }) {
    const t = useMessages();
    return (
        <Badge variant="outline" className="font-normal">
            {t.kinds[kind]}
        </Badge>
    );
}
