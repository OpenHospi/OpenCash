// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link } from '@inertiajs/react';
import { CopyIcon, FileTextIcon, InfoIcon, PackagePlusIcon, Undo2Icon } from 'lucide-react';

import { AccountLink } from '@/components/account-link';
import { type AssetLine, MakeAssetDialog } from '@/components/make-asset-dialog';
import type { Numbered } from '@/components/numbered-select';
import { Page } from '@/components/page';
import { Badge } from '@/components/ui/badge';
import { Button, buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Empty, EmptyHeader, EmptyMedia, EmptyTitle } from '@/components/ui/empty';
import {
    Table,
    TableBody,
    TableCaption,
    TableCell,
    TableFooter,
    TableHead,
    TableHeader,
    TableRow,
} from '@/components/ui/table';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip';
import { useFormat, useMessages } from '@/lang';
import receipt from '../../../fixtures/bon-papierhandel.svg';

interface Entry {
    number: string;
    date: string;
    description: string;
    postedBy: string;
    postedAt: string;
    rule?: string;
    reason?: string;
    corrects?: string;
    correctedBy?: string;
    reverses?: string;
    reversedBy?: string;
    lines: {
        number: string;
        name: string;
        kostenplaats: string | null;
        debit: number;
        credit: number;
        /** Set on a line on an asset account; `id` is the fixed asset made from it. */
        asset?: AssetLine & { id: number | null };
    }[];
    document: string | null;
    total: number;
}

/** Shows one posted entry: its audit line, its lines with the document beside them, and its correction links. */
export default function Boeking({
    canBook,
    entry,
    kostenplaatsen,
}: {
    canBook: boolean;
    entry: Entry;
    kostenplaatsen: Numbered[];
}) {
    const t = useMessages();
    const { date, dateTime, money } = useFormat();
    const b = t.boeking;
    const paired = Boolean(entry.reverses ?? entry.correctedBy);
    const links: [string, string | undefined][] = [
        [b.reverses, entry.reverses],
        [b.reversedBy, entry.reversedBy],
        [b.corrects, entry.corrects],
        [b.correctedBy, entry.correctedBy],
    ];

    return (
        <Page
            title={b.title(entry.number)}
            crumbs={[{ label: t.navigation.boekingen, href: '/_fixtures/boekingen' }]}
            line={`${date(entry.date)} · ${entry.description}`}
            action={
                canBook && (
                    <div className="flex gap-2">
                        <Link
                            href="/_fixtures/boekingen/nieuw?state=balanced"
                            className={buttonVariants({ variant: 'outline' })}
                        >
                            <CopyIcon data-icon="inline-start" />
                            <span className="hidden sm:inline">{t.boekingen.copy}</span>
                        </Link>
                        {!paired && (
                            <Link
                                href={`/_fixtures/boekingen/nieuw?correctie=${entry.number}`}
                                className={buttonVariants()}
                            >
                                <Undo2Icon data-icon="inline-start" />
                                {t.boekingen.correct}
                            </Link>
                        )}
                    </div>
                )
            }
        >
            <div className="grid grid-cols-1 items-start gap-6 lg:grid-cols-[minmax(0,3fr)_minmax(0,2fr)]">
                <div className="flex flex-col gap-6">
                    <dl className="grid gap-4 rounded-lg border p-4 sm:grid-cols-2">
                        <div>
                            <dt className="text-sm text-muted-foreground">{b.who}</dt>
                            <dd>{entry.postedBy}</dd>
                            {entry.rule && <dd className="text-sm text-muted-foreground">{entry.rule}</dd>}
                        </div>
                        <div>
                            <dt className="text-sm text-muted-foreground">{b.when}</dt>
                            <dd className="tabular-nums">{dateTime(entry.postedAt)}</dd>
                        </div>
                        {entry.reason && (
                            <div className="sm:col-span-2">
                                <dt className="text-sm text-muted-foreground">{t.boekingen.reason}</dt>
                                <dd>{entry.reason}</dd>
                            </div>
                        )}
                        {links.map(
                            ([label, number]) =>
                                number && (
                                    <div key={label}>
                                        <dt className="text-sm text-muted-foreground">{label}</dt>
                                        <dd>
                                            <Link
                                                href={`/_fixtures/boekingen/${number}`}
                                                className="font-medium underline underline-offset-4"
                                            >
                                                {number}
                                            </Link>
                                        </dd>
                                    </div>
                                ),
                        )}
                    </dl>
                    <div className="overflow-x-auto rounded-lg border">
                        <Table>
                            <TableCaption className="sr-only">{b.caption}</TableCaption>
                            <TableHeader className="bg-muted">
                                <TableRow>
                                    <TableHead scope="col">{t.rapporten.account}</TableHead>
                                    <TableHead scope="col" className="hidden sm:table-cell">
                                        {t.common.kostenplaats}
                                    </TableHead>
                                    <TableHead scope="col" className="text-right">
                                        <span className="inline-flex items-center gap-1">
                                            {t.rapporten.debit}
                                            <Tooltip>
                                                <TooltipTrigger
                                                    render={
                                                        <Button
                                                            variant="ghost"
                                                            size="icon-xs"
                                                            aria-label={b.debitWhy}
                                                        />
                                                    }
                                                >
                                                    <InfoIcon />
                                                </TooltipTrigger>
                                                <TooltipContent>{b.debitWhy}</TooltipContent>
                                            </Tooltip>
                                        </span>
                                    </TableHead>
                                    <TableHead scope="col" className="text-right">
                                        {t.rapporten.credit}
                                    </TableHead>
                                </TableRow>
                            </TableHeader>
                            <TableBody>
                                {entry.lines.map((line) => (
                                    <TableRow key={line.number}>
                                        <TableHead scope="row" className="font-normal whitespace-normal">
                                            <AccountLink number={line.number} name={line.name} />
                                            {line.asset && (
                                                <div className="mt-1">
                                                    {line.asset.id !== null ? (
                                                        <Link
                                                            href="/_fixtures/vaste-activa"
                                                            className={buttonVariants({
                                                                variant: 'link',
                                                                size: 'sm',
                                                                className: 'h-auto px-0',
                                                            })}
                                                        >
                                                            {t.vasteActiva.view}
                                                        </Link>
                                                    ) : (
                                                        canBook && (
                                                            <MakeAssetDialog
                                                                line={line.asset}
                                                                kostenplaatsen={kostenplaatsen}
                                                                trigger={
                                                                    <Button
                                                                        variant="outline"
                                                                        size="sm"
                                                                        aria-label={t.vasteActiva.makeOf(
                                                                            `${line.number} ${line.name}`,
                                                                        )}
                                                                    >
                                                                        <PackagePlusIcon data-icon="inline-start" />
                                                                        {t.vasteActiva.make}
                                                                    </Button>
                                                                }
                                                            />
                                                        )
                                                    )}
                                                </div>
                                            )}
                                        </TableHead>
                                        <TableCell className="hidden sm:table-cell">
                                            {line.kostenplaats ?? ''}
                                        </TableCell>
                                        <TableCell className="text-right tabular-nums">
                                            {line.debit ? money(line.debit) : ''}
                                        </TableCell>
                                        <TableCell className="text-right tabular-nums">
                                            {line.credit ? money(line.credit) : ''}
                                        </TableCell>
                                    </TableRow>
                                ))}
                            </TableBody>
                            <TableFooter>
                                <TableRow>
                                    <TableHead scope="row">{t.common.total}</TableHead>
                                    <TableCell className="hidden sm:table-cell" />
                                    <TableCell className="text-right tabular-nums">{money(entry.total)}</TableCell>
                                    <TableCell className="text-right tabular-nums">{money(entry.total)}</TableCell>
                                </TableRow>
                            </TableFooter>
                        </Table>
                    </div>
                </div>
                <Card>
                    <CardHeader>
                        <CardTitle className="flex items-center justify-between gap-2">
                            {b.document}
                            {entry.document && (
                                <Badge variant="outline" className="truncate font-normal">
                                    {entry.document}
                                </Badge>
                            )}
                        </CardTitle>
                    </CardHeader>
                    <CardContent>
                        {entry.document ? (
                            <img
                                src={receipt}
                                alt={t.documenten.preview(entry.document)}
                                className="w-full rounded-md border"
                            />
                        ) : (
                            <Empty>
                                <EmptyHeader>
                                    <EmptyMedia variant="icon">
                                        <FileTextIcon />
                                    </EmptyMedia>
                                    <EmptyTitle>{t.boekingen.noDocument}</EmptyTitle>
                                </EmptyHeader>
                            </Empty>
                        )}
                    </CardContent>
                </Card>
            </div>
        </Page>
    );
}
