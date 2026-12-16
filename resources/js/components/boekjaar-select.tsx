// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { Field, FieldLabel } from '@/components/ui/field';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { useMessages } from '@/lang';

/** Picks the boekjaar a page shows, labelled like the other filters of a page. */
export function BoekjaarSelect({ boekjaren }: { boekjaren: string[] }) {
    const t = useMessages();
    const [year = ''] = boekjaren;

    return (
        <Field orientation="horizontal" className="w-auto">
            <FieldLabel htmlFor="boekjaar" className="flex-none">
                {t.common.boekjaar}
            </FieldLabel>
            <Select defaultValue={year} items={boekjaren.map((value) => ({ value, label: value }))}>
                <SelectTrigger id="boekjaar" className="w-36">
                    <SelectValue />
                </SelectTrigger>
                <SelectContent>
                    {boekjaren.map((value) => (
                        <SelectItem key={value} value={value}>
                            {value}
                        </SelectItem>
                    ))}
                </SelectContent>
            </Select>
        </Field>
    );
}
