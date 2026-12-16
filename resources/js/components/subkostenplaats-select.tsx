// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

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
}

/**
 * Picks a subkostenplaats of the line's kostenplaats, or none (docs/ARCHITECTURE.md 4.5); only the
 * penningmeester creates them, in Instellingen. The caller keys it by the kostenplaats, so another
 * kostenplaats clears the choice.
 */
export function SubkostenplaatsSelect({ kostenplaats, subkostenplaatsen, ...props }: Props) {
    const a = useMessages().subkostenplaatsen;
    return <NumberedSelect {...props} label={a.label} none={a.none} items={subkostenplaatsen[kostenplaats] ?? []} />;
}
