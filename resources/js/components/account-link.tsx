// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link } from '@inertiajs/react';

import { Badge } from '@/components/ui/badge';
import { useMessages } from '@/lang';
import type { Messages } from '@/lang/nl';

/** Names an account's kind as the screens show it. */
export type AccountKind = keyof Messages['kinds'];

/** Links an account by its name, with its number small in front, to the account's own page. */
export function AccountLink({ number, name, href }: { number: string; name: string; href?: string }) {
    const t = useMessages();
    return (
        <Link
            href={href ?? `/_fixtures/rekening?nummer=${number}`}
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
