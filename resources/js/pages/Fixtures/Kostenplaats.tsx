// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { Link } from '@inertiajs/react';

import { type Subkostenplaats, SubkostenplaatsenTable } from '@/components/subkostenplaatsen-table';
import { Page } from '@/components/page';
import { buttonVariants } from '@/components/ui/button';
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useFormat, useMessages } from '@/lang';

interface Props {
    kostenplaats: { id: number; number: string; name: string; commissie: boolean; active: boolean };
    boekjaar: string;
    totals: { budget: number; baten: number; lasten: number; saldo: number };
    subkostenplaatsen: Subkostenplaats[] | null;
    /** The subkostenplaats whose lines show, or `zonder` for the lines without one. */
    filter: string | null;
    lines: {
        number: string;
        date: string;
        description: string;
        account: string;
        subkostenplaats: string | null;
        cents: number;
    }[];
}

/** One kostenplaats: its totals of the boekjaar, its subkostenplaatsen, and its recent lines or one subkostenplaats's. */
export default function Kostenplaats({ kostenplaats, boekjaar, totals, subkostenplaatsen, filter, lines }: Props) {
    const t = useMessages();
    const a = t.subkostenplaatsen;
    const { date, money } = useFormat();
    const filterName = filter === 'zonder' ? a.without : filter;
    const figures = [
        { label: t.figures.baten, value: totals.baten },
        { label: t.figures.lasten, value: totals.lasten },
        { label: t.figures.saldo, value: totals.saldo },
        { label: t.begroting.budget, value: totals.budget },
    ];

    return (
        <Page
            title={`${kostenplaats.number} ${kostenplaats.name}`}
            crumbs={[{ label: t.navigation.kostenplaatsRapport, href: '/_fixtures/rapporten/kostenplaatsen' }]}
            line={[
                kostenplaats.commissie && t.kostenplaatsen.commissie,
                !kostenplaats.active && t.kostenplaatsen.inactive,
                boekjaar,
            ]
                .filter(Boolean)
                .join(' · ')}
        >
            <div className="grid grid-cols-2 gap-4 lg:grid-cols-4">
                {figures.map((figure) => (
                    <Card key={figure.label}>
                        <CardHeader>
                            <CardDescription>{figure.label}</CardDescription>
                            <CardTitle className="text-2xl font-semibold tabular-nums">{money(figure.value)}</CardTitle>
                        </CardHeader>
                    </Card>
                ))}
            </div>
            {subkostenplaatsen && (
                <Card>
                    <CardHeader>
                        <CardTitle>
                            <h2>{a.list}</h2>
                        </CardTitle>
                    </CardHeader>
                    <CardContent>
                        <SubkostenplaatsenTable
                            kostenplaats={`${kostenplaats.number} ${kostenplaats.name}`}
                            subkostenplaatsen={subkostenplaatsen}
                        />
                    </CardContent>
                </Card>
            )}
            <Card>
                <CardHeader>
                    <CardTitle>
                        <h2>{filterName ? a.lines(filterName) : a.recent}</h2>
                    </CardTitle>
                    {filterName && (
                        <CardAction>
                            <Link
                                href={`/_fixtures/kostenplaatsen/${kostenplaats.id}`}
                                className={buttonVariants({ variant: 'outline', size: 'sm' })}
                            >
                                {a.allLines}
                            </Link>
                        </CardAction>
                    )}
                </CardHeader>
                <CardContent>
                    <Table stickyColumn>
                        <TableCaption className="sr-only">{filterName ? a.lines(filterName) : a.recent}</TableCaption>
                        <TableHeader>
                            <TableRow>
                                <TableHead>{t.common.date}</TableHead>
                                <TableHead>{t.common.description}</TableHead>
                                <TableHead className="hidden md:table-cell">{t.newBooking.account}</TableHead>
                                {subkostenplaatsen && !filter && (
                                    <TableHead className="hidden lg:table-cell">{a.label}</TableHead>
                                )}
                                <TableHead className="text-right">{t.common.amount}</TableHead>
                            </TableRow>
                        </TableHeader>
                        <TableBody>
                            {lines.map((line) => (
                                <TableRow key={`${line.number}-${line.account}`}>
                                    <TableCell className="tabular-nums">{date(line.date)}</TableCell>
                                    <TableCell className="whitespace-normal">
                                        {line.description}
                                        <div className="text-muted-foreground tabular-nums">{line.number}</div>
                                    </TableCell>
                                    <TableCell className="hidden md:table-cell">{line.account}</TableCell>
                                    {subkostenplaatsen && !filter && (
                                        <TableCell className="hidden lg:table-cell">
                                            {line.subkostenplaats ?? a.without}
                                        </TableCell>
                                    )}
                                    <TableCell className="text-right tabular-nums">{money(line.cents)}</TableCell>
                                </TableRow>
                            ))}
                        </TableBody>
                    </Table>
                </CardContent>
            </Card>
        </Page>
    );
}
