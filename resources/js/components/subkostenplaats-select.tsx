// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { type Numbered, NumberedSelect } from '@/components/numbered-select';
import { useMessages } from '@/lang';

/** The active subkostenplaatsen per kostenplaats as the server sends them; null while the vereniging has them off. */
export type Subkostenplaatsen = Partial<Record<string, Numbered[]>> | null;

interface Props {
    id: string;
    name: string;
    kostenplaats: string;
    subkostenplaatsen: Partial<Record<string, Numbered[]>>;
    defaultValue?: string | null;
    labelClassName?: string;
    labelledBy?: string;
    /** Opens the form for a new subkostenplaats under the line's kostenplaats. */
    onNew?: () => void;
    /** Hears the chosen subkostenplaats, or an empty string when it is cleared. */
    onValue?: (value: string) => void;
    /** The message of a refused value, shown under the field. */
    error?: string;
}

/**
 * Picks a subkostenplaats of the line's kostenplaats (docs/ARCHITECTURE.md 4.5). It starts empty and
 * stays optional, and it is not there while the kostenplaats has no active ones. The caller keys it
 * by the kostenplaats, so another kostenplaats clears the choice.
 */
export function SubkostenplaatsSelect({ kostenplaats, subkostenplaatsen, onNew, ...props }: Props) {
    const a = useMessages().subkostenplaatsen;
    const items = subkostenplaatsen[kostenplaats] ?? [];
    // An empty cell keeps the columns of a wide booking line in place.
    return items.length > 0 ? (
        <NumberedSelect
            {...props}
            label={a.label}
            items={items}
            optional
            action={onNew && { label: a.new, onSelect: onNew }}
        />
    ) : (
        <div className="max-@3xl:hidden" />
    );
}
