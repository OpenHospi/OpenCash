// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link } from '@inertiajs/react';

import { KindBadge, type AccountKind } from '@/components/account-link';
import { ExportMenu } from '@/components/export-menu';
import { BoekjaarSelect, type Boekjaren } from '@/components/boekjaar-select';
import { Page } from '@/components/page';
import { Badge } from '@/components/ui/badge';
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
import { useFormat, useMessages } from '@/lang';

interface Line {
    /** The entry's id, which its page opens on. */
    id: number;
    number: string;
    date: string;
    description: string;
    kostenplaats: string | null;
    debit: number;
    credit: number;
    saldo: number;
    /** The entry reverses another, or another reverses it. */
    corrected: boolean;
}

interface Props {
    account: { id: number; number: string; name: string; kind: AccountKind };
    boekjaren: Boekjaren;
    begin: { date: string; saldo: number };
    end: { date: string; saldo: number };
    lines: Line[];
}

/** Shows one account in the boekjaar: beginsaldo, every line with the saldo the server computed, and eindsaldo. */
export default function Rekening({ account, boekjaren, begin, end, lines }: Props) {
    const t = useMessages();
    const r = t.rekening;
    const { date, money } = useFormat();
    const year = boekjaren.list.find((boekjaar) => boekjaar.id === boekjaren.shown)?.label ?? '';
    const title = `${account.number} ${account.name}`;
    const entry = (line: Line) => (
        <Link
            href={`/boekingen/${line.id}`}
            className="font-medium text-foreground underline-offset-4 hover:underline"
            aria-label={r.openEntry(line.number)}
        >
            {line.number}
        </Link>
    );

    return (
        <Page
            title={title}
            crumbs={[
                { label: t.navigation.rapporten },
                { label: t.navigation.grootboek, href: `/rapporten/grootboek?boekjaar=${boekjaren.shown}` },
            ]}
            line={<KindBadge kind={account.kind} />}
            action={<ExportMenu href={`/rapporten/grootboek/${account.id}?boekjaar=${boekjaren.shown}`} />}
            filters={<BoekjaarSelect boekjaren={boekjaren} href={`/rapporten/grootboek/${account.id}`} />}
        >
            <div className="overflow-x-auto rounded-lg border">
                <Table>
                    <TableCaption className="sr-only">{r.caption(title, year)}</TableCaption>
                    <TableHeader className="bg-muted">
                        <TableRow>
                            <TableHead scope="col" className="hidden sm:table-cell">
                                {t.common.date}
                            </TableHead>
                            <TableHead scope="col" className="hidden sm:table-cell">
                                {r.entry}
                            </TableHead>
                            <TableHead scope="col">{t.common.description}</TableHead>
                            <TableHead scope="col" className="hidden lg:table-cell">
                                {t.common.kostenplaats}
                            </TableHead>
                            <TableHead scope="col" className="text-right max-sm:px-1">
                                {t.rapporten.debit}
                            </TableHead>
                            <TableHead scope="col" className="text-right max-sm:px-1">
                                {t.rapporten.credit}
                            </TableHead>
                            <TableHead scope="col" className="text-right max-sm:px-1">
                                {r.saldo}
                            </TableHead>
                        </TableRow>
                    </TableHeader>
                    <TableBody>
                        <TableRow className="bg-muted/50">
                            <TableCell className="hidden tabular-nums sm:table-cell">{date(begin.date)}</TableCell>
                            <TableCell className="hidden sm:table-cell" />
                            <TableHead scope="row">{r.begin}</TableHead>
                            <TableCell className="hidden lg:table-cell" />
                            <TableCell />
                            <TableCell />
                            <TableCell className="text-right font-medium tabular-nums max-sm:px-1">
                                {money(begin.saldo)}
                            </TableCell>
                        </TableRow>
                        {lines.map((line, index) => (
                            <TableRow
                                key={`${line.id}-${index}`}
                                className={line.corrected ? 'text-muted-foreground' : undefined}
                            >
                                <TableCell className="hidden tabular-nums sm:table-cell">{date(line.date)}</TableCell>
                                <TableCell className="hidden tabular-nums sm:table-cell">{entry(line)}</TableCell>
                                <TableCell className="whitespace-normal hyphens-auto max-sm:wrap-anywhere sm:max-w-64">
                                    <div className="text-muted-foreground tabular-nums sm:hidden">
                                        {entry(line)} · {date(line.date)}
                                    </div>
                                    {line.description}
                                    {line.corrected && (
                                        <Badge variant="outline" className="ml-2 font-normal">
                                            {r.corrected}
                                        </Badge>
                                    )}
                                </TableCell>
                                <TableCell className="hidden lg:table-cell">{line.kostenplaats ?? ''}</TableCell>
                                <TableCell className="text-right tabular-nums max-sm:px-1">
                                    {line.debit ? money(line.debit) : ''}
                                </TableCell>
                                <TableCell className="text-right tabular-nums max-sm:px-1">
                                    {line.credit ? money(line.credit) : ''}
                                </TableCell>
                                <TableCell className="text-right tabular-nums max-sm:px-1">
                                    {money(line.saldo)}
                                </TableCell>
                            </TableRow>
                        ))}
                    </TableBody>
                    <TableFooter>
                        <TableRow>
                            <TableCell className="hidden tabular-nums sm:table-cell">{date(end.date)}</TableCell>
                            <TableCell className="hidden sm:table-cell" />
                            <TableHead scope="row">{r.end}</TableHead>
                            <TableCell className="hidden lg:table-cell" />
                            <TableCell />
                            <TableCell />
                            <TableCell className="text-right tabular-nums max-sm:px-1">{money(end.saldo)}</TableCell>
                        </TableRow>
                    </TableFooter>
                </Table>
            </div>
        </Page>
    );
}
