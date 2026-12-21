// SPDX-FileCopyrightText: shadcn
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { SearchIcon, XIcon } from 'lucide-react';
import { type ReactNode, useEffect, useRef, useState } from 'react';

import { DataTableFacetedFilter } from '@/components/data-table/faceted-filter';
import type { FacetFilter, TableChange, TableState } from '@/components/data-table/state';
import { Button } from '@/components/ui/button';
import { InputGroup, InputGroupAddon, InputGroupInput } from '@/components/ui/input-group';
import { useMessages } from '@/lang';

interface Props {
    state: TableState;
    filters: FacetFilter[];
    /** The search's placeholder and its accessible name. */
    search: { placeholder: string; label: string };
    narrowed: boolean;
    onChange: (change: TableChange) => void;
    onReset: (change: TableChange) => void;
    controls?: ReactNode;
}

const DEBOUNCE_MS = 300;

// The toolbar of shadcn/ui's Tasks example: the search, a faceted filter per facet and the reset.
/** The search, the faceted filters and "Wis filters" above a data table. */
export function DataTableToolbar({ state, filters, search, narrowed, onChange, onReset, controls }: Props) {
    const t = useMessages().table;
    const [typed, setTyped] = useState(state.query.zoek ?? '');
    const asked = useRef(state.query.zoek ?? '');
    useEffect(() => {
        const zoek = typed.trim();
        if (zoek === asked.current) return;
        const timer = setTimeout(() => {
            asked.current = zoek;
            onChange({ zoek: zoek || null });
        }, DEBOUNCE_MS);
        return () => clearTimeout(timer);
    }, [typed, onChange]);

    return (
        <div className="flex flex-wrap items-center gap-2">
            <InputGroup className="h-8 w-full sm:w-72">
                <InputGroupAddon>
                    <SearchIcon />
                </InputGroupAddon>
                <InputGroupInput
                    type="search"
                    role="searchbox"
                    value={typed}
                    onChange={(event) => setTyped(event.target.value)}
                    aria-label={search.label}
                    placeholder={search.placeholder}
                />
            </InputGroup>
            {filters.map((filter) => (
                <DataTableFacetedFilter
                    key={filter.name}
                    filter={filter}
                    facet={state.facets[filter.name] ?? { picked: [], counts: {} }}
                    onPick={(picked) => onChange({ facets: { [filter.name]: picked } })}
                />
            ))}
            {controls}
            {narrowed && (
                <Button
                    variant="ghost"
                    size="sm"
                    onClick={() => {
                        setTyped('');
                        asked.current = '';
                        onReset({
                            zoek: null,
                            facets: Object.fromEntries(filters.map((filter) => [filter.name, filter.defaults ?? []])),
                        });
                    }}
                >
                    {t.reset}
                    <XIcon data-icon="inline-end" />
                </Button>
            )}
        </div>
    );
}
