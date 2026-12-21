// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link } from '@inertiajs/react';
import { cn } from 'cn';
import { type ComponentProps } from 'react';

/** The classes of a card that a `CardLink` opens: it lights up on hover and carries the link's focus ring. */
export const linkCard =
    'relative transition-colors hover:bg-muted/50 hover:ring-primary/50 has-focus-visible:ring-[3px] has-focus-visible:ring-ring/50';

/** The one link of a card; it stretches over the card, so a click anywhere on the card opens the page. */
export function CardLink({ className, ...props }: ComponentProps<typeof Link>) {
    return <Link className={cn('outline-none after:absolute after:inset-0', className)} {...props} />;
}
