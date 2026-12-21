// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

/** The page of a data table the server rendered. */
export interface TablePage {
    current: number;
    last: number;
    total: number;
    perPage: number;
}

/** The values picked of one facet and how many rows of the search have each value. */
export interface FacetState {
    /** Ids arrive as numbers; the table compares them as text. */
    picked: (string | number)[];
    counts: Record<string, number>;
}

/** The state of a data table as the server renders it in the `table` prop (`src/http/table.rs`). */
export interface TableState {
    page: TablePage;
    query: { zoek: string | null; sort: string; dir: 'asc' | 'desc' };
    facets: Record<string, FacetState>;
}

/** A facet the toolbar offers: its query name, its title, its options and the values it starts with. */
export interface FacetFilter {
    name: string;
    title: string;
    options: { value: string; label: string }[];
    /** The values the server picks when the query names none. */
    defaults?: string[];
}

/** What a change of the table asks: every field left out keeps its value. */
export interface TableChange {
    zoek?: string | null;
    sort?: string;
    dir?: 'asc' | 'desc';
    page?: number;
    perPage?: number;
    facets?: Record<string, string[]>;
}

export const PER_PAGE = 50;

/** The values picked of a facet, as text. */
export const pickedOf = (state: TableState, name: string): string[] => (state.facets[name]?.picked ?? []).map(String);

const same = (one: string[], other: string[]) =>
    one.length === other.length && one.every((value) => other.includes(value));

/**
 * The URL of the table at `href` after a change, without the defaults; a new search, sort, page
 * size or facet starts at page 1. A query `href` carries, such as the boekjaar, stays.
 */
export function tableHref(
    href: string,
    state: TableState,
    filters: FacetFilter[],
    sorting: { sort: string; dir: 'asc' | 'desc' },
    change: TableChange,
): string {
    const zoek = change.zoek === undefined ? state.query.zoek : change.zoek;
    const sort = change.sort ?? state.query.sort;
    const dir = change.dir ?? state.query.dir;
    const perPage = change.perPage ?? state.page.perPage;
    const page = change.page ?? 1;
    const [path, own] = href.split('?');
    const params = new URLSearchParams(own);
    if (zoek) params.set('zoek', zoek);
    for (const filter of filters) {
        const picked = change.facets?.[filter.name] ?? pickedOf(state, filter.name);
        if (!same(picked, filter.defaults ?? [])) {
            for (const value of picked) params.append(`${filter.name}[]`, value);
        }
    }
    if (sort !== sorting.sort) params.set('sort', sort);
    if (dir !== sorting.dir) params.set('dir', dir);
    if (perPage !== PER_PAGE) params.set('per_page', String(perPage));
    if (page > 1) params.set('page', String(page));
    const text = params.toString();
    return text ? `${path}?${text}` : path;
}

/** Whether the search or a facet narrows the table beyond its defaults. */
export function narrowed(state: TableState, filters: FacetFilter[]): boolean {
    return (
        state.query.zoek !== null ||
        filters.some((filter) => !same(pickedOf(state, filter.name), filter.defaults ?? []))
    );
}
