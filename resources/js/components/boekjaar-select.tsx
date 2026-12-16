// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { Label } from '@/components/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { useMessages } from '@/lang';

/** Picks the boekjaar a page shows, with a label only a screen reader reads. */
export function BoekjaarSelect({ boekjaren }: { boekjaren: string[] }) {
    const t = useMessages();
    const [year = ''] = boekjaren;

    return (
        <>
            <Label htmlFor="boekjaar" className="sr-only">
                {t.common.boekjaar}
            </Label>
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
        </>
    );
}
