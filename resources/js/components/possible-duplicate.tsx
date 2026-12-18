// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { CopyIcon } from 'lucide-react';

import { Badge } from '@/components/ui/badge';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip';
import { useMessages } from '@/lang';

/** Marks a bank line that may repeat a line read before, with why behind a tooltip. */
export function PossibleDuplicate() {
    const v = useMessages().teVerwerken;

    return (
        <Tooltip>
            <TooltipTrigger render={<Badge variant="outline" tabIndex={0} />}>
                <CopyIcon />
                {v.possibleDuplicate}
            </TooltipTrigger>
            <TooltipContent>{v.possibleDuplicateWhy}</TooltipContent>
        </Tooltip>
    );
}
