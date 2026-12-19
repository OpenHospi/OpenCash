// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Avatar, AvatarFallback, AvatarImage } from '@/components/ui/avatar';

/** Returns the initials of the first two words of a name, such as "SP" for "Studievereniging Proef". */
export function initials(name: string): string {
    return name
        .split(/\s+/)
        .filter((word) => /\p{L}|\p{N}/u.test(word))
        .slice(0, 2)
        .map((word) => (word.match(/\p{L}|\p{N}/u)?.[0] ?? '').toUpperCase())
        .join('');
}

/**
 * Shows a vereniging by its approved logo, or by its initials on the brand colour; the name next to it is
 * what is read out.
 */
export function VerenigingAvatar({
    name,
    logo = null,
    size = 'default',
}: {
    name: string;
    logo?: string | null;
    size?: 'default' | 'sm' | 'lg';
}) {
    return (
        <Avatar size={size} aria-hidden="true">
            {logo?.startsWith('/logos/') && <AvatarImage src={logo} alt="" />}
            <AvatarFallback className="bg-primary text-xs font-semibold text-primary-foreground">
                {initials(name)}
            </AvatarFallback>
        </Avatar>
    );
}
