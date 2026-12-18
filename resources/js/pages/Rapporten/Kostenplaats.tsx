// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link } from '@inertiajs/react';

import { BudgetWarningMark } from '@/components/budget-report';
import { ExportMenu } from '@/components/export-menu';
import { BoekjaarSelect, type Boekjaren } from '@/components/boekjaar-select';
import { Page } from '@/components/page';
import { type Subkostenplaats, SubkostenplaatsenTable } from '@/components/subkostenplaatsen-table';
import { buttonVariants } from '@/components/ui/button';
import {
    Card,
    CardAction,
    CardContent,
    CardDescription,
    CardFooter,
    CardHeader,
    CardTitle,
} from '@/components/ui/card';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useFormat, useMessages } from '@/lang';
import { cn } from 'cn';

interface Props {
    kostenplaats: { id: number; number: string; name: string; commissie: boolean; active: boolean };
    boekjaren: Boekjaren;
    totals: { baten: number; lasten: number; saldo: number };
    /** The begrote saldo in the current version, the realised saldo less it and the warning on the lasten; null without a begroting. */
    budget: { saldo: number; left: number; warning: 'near' | 'over' | null } | null;
    /** Null when the kostenplaats has no subkostenplaatsen; the last row is "Zonder subkostenplaats". */
    subkostenplaatsen: Subkostenplaats[] | null;
    /** The subkostenplaats whose lines show, named, or with a null name for the lines without one. */
    filter: { name: string | null } | null;
    lines: {
        /** Null for a line of the XAF the vereniging switched with. */
        id: number | null;
        number: string;
        date: string;
        description: string;
        account: string;
        subkostenplaats: string | null;
        /** Positive for baten, negative for lasten. */
        cents: number;
    }[];
}

/** One kostenplaats in the boekjaar: its figures, the same per subkostenplaats, and its lines. */
export default function Kostenplaats({
    kostenplaats,
    boekjaren,
    totals,
    budget,
    subkostenplaatsen,
    filter,
    lines,
}: Props) {
    const t = useMessages();
    const a = t.subkostenplaatsen;
    const { date, money, signed } = useFormat();
    const year = boekjaren.list.find((boekjaar) => boekjaar.id === boekjaren.shown)?.label ?? '';
    const title = `${kostenplaats.number} ${kostenplaats.name}`;
    const href = `/rapporten/kostenplaatsen/${kostenplaats.id}`;
    const filterName = filter && (filter.name ?? a.without);
    const heading = filterName ? a.lines(filterName) : a.recent;
    const figures = [
        { label: t.figures.baten, value: totals.baten },
        { label: t.figures.lasten, value: totals.lasten },
        { label: t.figures.saldo, value: totals.saldo },
    ];

    return (
        <Page
            title={title}
            crumbs={[
                { label: t.navigation.rapporten },
                {
                    label: t.navigation.kostenplaatsRapport,
                    href: `/rapporten/kostenplaatsen?boekjaar=${boekjaren.shown}`,
                },
            ]}
            line={[
                kostenplaats.commissie && t.kostenplaatsen.commissie,
                !kostenplaats.active && t.kostenplaatsen.inactive,
            ]
                .filter(Boolean)
                .join(' · ')}
            action={<ExportMenu href={`${href}?boekjaar=${boekjaren.shown}`} />}
            filters={<BoekjaarSelect boekjaren={boekjaren} href={href} />}
        >
            <div className={cn('grid grid-cols-1 gap-4 sm:grid-cols-3', budget && 'sm:grid-cols-2 lg:grid-cols-4')}>
                {figures.map((figure) => (
                    <Card key={figure.label}>
                        <CardHeader>
                            <CardDescription>{figure.label}</CardDescription>
                            <CardTitle className="text-2xl font-semibold tabular-nums">{money(figure.value)}</CardTitle>
                        </CardHeader>
                    </Card>
                ))}
                {budget && (
                    <Card>
                        <CardHeader>
                            <CardDescription>{t.begroting.budget}</CardDescription>
                            <CardTitle className="text-2xl font-semibold tabular-nums">{money(budget.saldo)}</CardTitle>
                        </CardHeader>
                        <CardFooter className="gap-1 text-sm text-muted-foreground">
                            {budget.warning ? (
                                <BudgetWarningMark warning={budget.warning} text="visible" />
                            ) : (
                                t.begroting.left
                            )}
                            <span className="tabular-nums">{signed(budget.left)}</span>
                        </CardFooter>
                    </Card>
                )}
            </div>
            {subkostenplaatsen && (
                <Card>
                    <CardHeader>
                        <CardTitle>
                            <h2>{a.list}</h2>
                        </CardTitle>
                    </CardHeader>
                    <CardContent>
                        <SubkostenplaatsenTable kostenplaats={title} subkostenplaatsen={subkostenplaatsen} />
                    </CardContent>
                </Card>
            )}
            <Card>
                <CardHeader>
                    <CardTitle>
                        <h2>{heading}</h2>
                    </CardTitle>
                    {filter && (
                        <CardAction>
                            <Link
                                href={`${href}?boekjaar=${boekjaren.shown}`}
                                className={buttonVariants({ variant: 'outline', size: 'sm' })}
                            >
                                {a.allLines}
                            </Link>
                        </CardAction>
                    )}
                </CardHeader>
                <CardContent>
                    {lines.length === 0 ? (
                        <p className="text-muted-foreground">{t.rapporten.empty}</p>
                    ) : (
                        <Table>
                            <TableCaption className="sr-only">{t.rapporten.caption(heading, year)}</TableCaption>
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
                                {lines.map((line, index) => (
                                    <TableRow key={`${line.id}-${index}`}>
                                        <TableCell className="tabular-nums">{date(line.date)}</TableCell>
                                        <TableCell className="whitespace-normal">
                                            {line.description}
                                            <div className="text-muted-foreground tabular-nums">
                                                {line.id === null ? (
                                                    line.number
                                                ) : (
                                                    <Link
                                                        href={`/boekingen/${line.id}`}
                                                        className="underline-offset-4 hover:underline"
                                                        aria-label={t.rekening.openEntry(line.number)}
                                                    >
                                                        {line.number}
                                                    </Link>
                                                )}
                                            </div>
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
                    )}
                </CardContent>
            </Card>
        </Page>
    );
}
