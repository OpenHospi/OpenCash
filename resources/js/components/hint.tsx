// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { InfoIcon, type LucideIcon } from 'lucide-react';
import { useId } from 'react';

import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip';

/** An info button whose tooltip carries an explanation the page works without. */
export function Hint({ text }: { text: string }) {
    return (
        <Tooltip>
            <TooltipTrigger render={<Button type="button" variant="ghost" size="icon-xs" aria-label={text} />}>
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
