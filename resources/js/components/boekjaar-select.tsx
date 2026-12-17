// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router } from '@inertiajs/react';

import { Field, FieldLabel } from '@/components/ui/field';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { useMessages } from '@/lang';

/** The boekjaren a page may show, by id and label, and the one it shows. */
export interface Boekjaren {
    list: { id: number; label: string }[];
    shown: number;
}

type Props =
    | { boekjaren: string[] }
    /** Opens `href` with the chosen boekjaar as `?boekjaar=`. */
    | { boekjaren: Boekjaren; href: string };

/** Picks the boekjaar a page shows, labelled like the other filters of a page. */
export function BoekjaarSelect(props: Props) {
    const t = useMessages();
    const items = Array.isArray(props.boekjaren)
        ? props.boekjaren.map((label) => ({ value: label, label }))
        : props.boekjaren.list.map(({ id, label }) => ({ value: String(id), label }));
    const value = Array.isArray(props.boekjaren) ? (items[0]?.value ?? '') : String(props.boekjaren.shown);

    return (
        <Field orientation="horizontal" className="w-auto">
            <FieldLabel htmlFor="boekjaar" className="flex-none">
                {t.common.boekjaar}
            </FieldLabel>
            <Select
                {...('href' in props
                    ? {
                          value,
                          onValueChange: (boekjaar: string | null) => boekjaar && router.get(props.href, { boekjaar }),
                      }
                    : { defaultValue: value })}
                items={items}
            >
                <SelectTrigger id="boekjaar" className="w-36">
                    <SelectValue />
                </SelectTrigger>
                <SelectContent>
                    {items.map((item) => (
                        <SelectItem key={item.value} value={item.value}>
                            {item.label}
                        </SelectItem>
                    ))}
                </SelectContent>
            </Select>
        </Field>
    );
}
