// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { ChevronDownIcon, DownloadIcon } from 'lucide-react';

import { Button } from '@/components/ui/button';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuItem,
    DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { useMessages } from '@/lang';

type Format = 'xlsx' | 'csv' | 'pdf';

/** Offers a report in `formats`, by default Excel, CSV and PDF; the server builds the file at `href` with `formaat` added. */
export function ExportMenu({ href, formats = ['xlsx', 'csv', 'pdf'] }: { href?: string; formats?: Format[] }) {
    const e = useMessages().exporteren;

    return (
        <DropdownMenu>
            <DropdownMenuTrigger render={<Button variant="outline" />}>
                <DownloadIcon data-icon="inline-start" />
                {e.label}
                <ChevronDownIcon data-icon="inline-end" />
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end">
                {formats.map((format) => (
                    <DropdownMenuItem
                        key={format}
                        render={
                            href ? (
                                <a href={`${href}${href.includes('?') ? '&' : '?'}formaat=${format}`} download />
                            ) : undefined
                        }
                    >
                        {e.formats[format]}
                    </DropdownMenuItem>
                ))}
            </DropdownMenuContent>
        </DropdownMenu>
    );
}
