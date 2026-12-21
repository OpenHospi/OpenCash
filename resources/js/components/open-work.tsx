// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link } from '@inertiajs/react';
import { ChevronRightIcon } from 'lucide-react';

import { Item, ItemActions, ItemContent, ItemDescription, ItemGroup, ItemTitle } from '@/components/ui/item';
import { useFormat, useMessages } from '@/lang';

/** One line of what is still open, as the server counts it, with the list it links to. */
export type OpenWorkItem = { href: string } & (
    | { kind: 'bankLines' | 'beoordelen' | 'uitbetalen' | 'documenten' | 'concepten'; count: number }
    | { kind: 'openPosten'; count: number; receivable: number; payable: number }
    | { kind: 'bank'; name: string; statement: string | null; difference: number | null; gap: boolean }
    | { kind: 'boekjaar'; label: string; due: string }
);

/** Lists what is still open, each line a link to its list; nothing to tick and nothing blocks. */
export function OpenWork({ items }: { items: OpenWorkItem[] }) {
    const t = useMessages().home.openWork;
    const { date, money } = useFormat();

    if (items.length === 0) {
        return <p className="text-sm text-muted-foreground">{t.empty}</p>;
    }

    const lines = (item: OpenWorkItem): [string, string?] => {
        switch (item.kind) {
            case 'openPosten':
                return [t.openPosten(item.count), t.openPostenLine(money(item.receivable), money(item.payable))];
            case 'bank':
                return [
                    item.name,
                    [
                        item.statement ? t.statement(date(item.statement)) : t.noStatement,
                        item.difference !== null && t.difference(money(item.difference)),
                        item.gap && t.gap,
                    ]
                        .filter(Boolean)
                        .join(' · '),
                ];
            case 'boekjaar':
                return [t.boekjaar(item.label), t.due(date(item.due))];
            default:
                return [t[item.kind](item.count)];
        }
    };

    return (
        <ItemGroup className="gap-2">
            {items.map((item) => {
                const [title, description] = lines(item);
                return (
                    <Item key={item.href + title} variant="outline" size="sm" render={<Link href={item.href} />}>
                        <ItemContent>
                            <ItemTitle>{title}</ItemTitle>
                            {description && <ItemDescription>{description}</ItemDescription>}
                        </ItemContent>
                        <ItemActions>
                            <ChevronRightIcon className="size-4" />
                        </ItemActions>
                    </Item>
                );
            })}
        </ItemGroup>
    );
}

/** The open lines inside a handover dialog, under a small heading. */
export function OpenWorkBlock({ items }: { items: OpenWorkItem[] }) {
    const t = useMessages().home.openWork;

    return (
        <section aria-labelledby="open-work" className="grid gap-2">
            <h3 id="open-work" className="text-sm font-medium">
                {t.heading}
            </h3>
            <OpenWork items={items} />
        </section>
    );
}
