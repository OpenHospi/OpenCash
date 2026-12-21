// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { InfoIcon, type LucideIcon } from 'lucide-react';
import { useId } from 'react';

import { Badge } from '@/components/ui/badge';
import { Button, buttonVariants } from '@/components/ui/button';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip';

/**
 * An info button whose tooltip carries an explanation the page works without; with `href` it opens
 * that page of the manual in a new tab.
 */
export function Hint({ text, href }: { text: string; href?: string }) {
    const trigger = href ? (
        <a
            href={href}
            target="_blank"
            rel="noreferrer"
            aria-label={text}
            className={buttonVariants({ variant: 'ghost', size: 'icon-xs' })}
        />
    ) : (
        <Button type="button" variant="ghost" size="icon-xs" aria-label={text} />
    );

    return (
        <Tooltip>
            <TooltipTrigger render={trigger}>
                <InfoIcon />
            </TooltipTrigger>
            <TooltipContent className="max-w-64">{text}</TooltipContent>
        </Tooltip>
    );
}

/**
 * A short badge whose tooltip says it in full. The tooltip renders only while open, so the badge
 * takes its description from hidden text, which `aria-describedby` still reads.
 */
export function HintBadge({ icon: Icon, label, text }: { icon: LucideIcon; label: string; text: string }) {
    const id = useId();

    return (
        <>
            <Tooltip>
                <TooltipTrigger render={<Badge variant="outline" tabIndex={0} aria-describedby={id} />}>
                    <Icon />
                    {label}
                </TooltipTrigger>
                <TooltipContent>{text}</TooltipContent>
            </Tooltip>
            <span id={id} hidden>
                {text}
            </span>
        </>
    );
}
