// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { InfoIcon } from 'lucide-react';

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
