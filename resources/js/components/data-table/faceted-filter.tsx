// SPDX-FileCopyrightText: shadcn
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { CheckIcon, PlusCircleIcon } from 'lucide-react';
import { cn } from 'cn';

import type { FacetFilter, FacetState } from '@/components/data-table/state';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import {
    Command,
    CommandEmpty,
    CommandGroup,
    CommandInput,
    CommandItem,
    CommandList,
    CommandSeparator,
} from '@/components/ui/command';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { Separator } from '@/components/ui/separator';
import { useMessages } from '@/lang';

interface Props {
    filter: FacetFilter;
    facet: FacetState;
    onPick: (picked: string[]) => void;
}

// The faceted filter of shadcn/ui's Tasks example, with the picks and the counts of the server.
/** A dashed button that opens the options of one facet with their counts, and shows what is picked. */
export function DataTableFacetedFilter({ filter, facet, onPick }: Props) {
    const t = useMessages().table;
    const picked = new Set(facet.picked);
    const toggle = (value: string) => {
        const next = picked.has(value) ? facet.picked.filter((pick) => pick !== value) : [...facet.picked, value];
        // A facet the server narrows by default shows everything when the last value goes.
        onPick(next.length === 0 && filter.defaults ? filter.options.map((option) => option.value) : next);
    };

    return (
        <Popover>
            <PopoverTrigger render={<Button variant="outline" size="sm" className="border-dashed" />}>
                <PlusCircleIcon data-icon="inline-start" />
                {filter.title}
                {picked.size > 0 && (
                    <>
                        <Separator orientation="vertical" className="mx-1 h-4" />
                        <Badge variant="secondary" className="rounded-sm px-1 font-normal lg:hidden">
                            {picked.size}
                        </Badge>
                        <span className="hidden gap-1 lg:flex">
                            {picked.size > 2 ? (
                                <Badge variant="secondary" className="rounded-sm px-1 font-normal">
                                    {t.selected(picked.size)}
                                </Badge>
                            ) : (
                                filter.options
                                    .filter((option) => picked.has(option.value))
                                    .map((option) => (
                                        <Badge
                                            key={option.value}
                                            variant="secondary"
                                            className="rounded-sm px-1 font-normal"
                                        >
                                            {option.label}
                                        </Badge>
                                    ))
                            )}
                        </span>
                    </>
                )}
            </PopoverTrigger>
            <PopoverContent className="w-56 p-0" align="start">
                <Command>
                    <CommandInput placeholder={filter.title} aria-label={t.filterIn(filter.title)} />
                    <CommandList>
                        <CommandEmpty>{t.noResults}</CommandEmpty>
                        <CommandGroup>
                            {filter.options.map((option) => {
                                const selected = picked.has(option.value);
                                return (
                                    <CommandItem
                                        key={option.value}
                                        value={option.label}
                                        onSelect={() => toggle(option.value)}
                                        role="option"
                                        aria-selected={selected}
                                        className="[&>svg:last-child]:hidden"
                                    >
                                        <span
                                            aria-hidden
                                            className={cn(
                                                'flex size-4 items-center justify-center rounded-[4px] border',
                                                selected
                                                    ? 'border-primary bg-primary text-primary-foreground'
                                                    : 'border-input [&_svg]:invisible',
                                            )}
                                        >
                                            <CheckIcon className="size-3.5 text-primary-foreground" />
                                        </span>
                                        <span>{option.label}</span>
                                        {(facet.counts[option.value] ?? 0) > 0 && (
                                            <span className="ml-auto font-mono text-xs text-muted-foreground tabular-nums">
                                                {facet.counts[option.value]}
                                            </span>
                                        )}
                                    </CommandItem>
                                );
                            })}
                        </CommandGroup>
                        {picked.size > 0 && !filter.defaults && (
                            <>
                                <CommandSeparator />
                                <CommandGroup>
                                    <CommandItem onSelect={() => onPick([])} className="justify-center text-center">
                                        {t.reset}
                                    </CommandItem>
                                </CommandGroup>
                            </>
                        )}
                    </CommandList>
                </Command>
            </PopoverContent>
        </Popover>
    );
}
