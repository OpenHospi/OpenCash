// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { AccountLink, type AccountKind, KindBadge } from '@/components/account-link';
import { ExportMenu } from '@/components/export-menu';
import { BoekjaarSelect, type Boekjaren } from '@/components/boekjaar-select';
import { Page } from '@/components/page';
import { Card, CardContent } from '@/components/ui/card';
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

interface Props {
    boekjaren: Boekjaren;
    rows: { id: number; number: string; name: string; kind: AccountKind; debit: number; credit: number }[];
    /** The result of earlier boekjaren that no resultaatbestemming booked yet. */
    earlierResult: { debit: number; credit: number } | null;
    total: { debit: number; credit: number };
}

/** The saldo of every account at the end of the boekjaar, with the totals the server computed. */
export default function Saldibalans({ boekjaren, rows, earlierResult, total }: Props) {
    const t = useMessages();
    const { money } = useFormat();
    const year = boekjaren.list.find((boekjaar) => boekjaar.id === boekjaren.shown)?.label ?? '';
    const amount = (cents: number) => (cents ? money(cents) : '');

    return (
        <Page
            title={t.navigation.saldibalans}
            crumbs={[{ label: t.navigation.rapporten }]}
            action={<ExportMenu href={`/rapporten/saldibalans?boekjaar=${boekjaren.shown}`} />}
            filters={<BoekjaarSelect boekjaren={boekjaren} href="/rapporten/saldibalans" />}
        >
            <Card>
                <CardContent>
                    <Table>
                        <TableCaption className="sr-only">
                            {t.rapporten.caption(t.navigation.saldibalans, year)}
                        </TableCaption>
                        <TableHeader>
                            <TableRow>
                                <TableHead>{t.rapporten.account}</TableHead>
                                <TableHead className="hidden sm:table-cell">{t.rapporten.kind}</TableHead>
                                <TableHead className="text-right">{t.rapporten.debit}</TableHead>
                                <TableHead className="text-right">{t.rapporten.credit}</TableHead>
                            </TableRow>
                        </TableHeader>
                        <TableBody>
                            {rows.map((row) => (
                                <TableRow key={row.id}>
                                    <TableHead
                                        scope="row"
                                        className="font-normal whitespace-normal hyphens-auto max-sm:wrap-anywhere"
                                    >
                                        <AccountLink
                                            number={row.number}
                                            name={row.name}
                                            href={`/rapporten/grootboek/${row.id}?boekjaar=${boekjaren.shown}`}
                                        />
                                    </TableHead>
                                    <TableCell className="hidden sm:table-cell">
                                        <KindBadge kind={row.kind} />
                                    </TableCell>
                                    <TableCell className="text-right tabular-nums">{amount(row.debit)}</TableCell>
                                    <TableCell className="text-right tabular-nums">{amount(row.credit)}</TableCell>
                                </TableRow>
                            ))}
                            {earlierResult && (
                                <TableRow>
                                    <TableHead scope="row" className="font-normal whitespace-normal">
                                        {t.rapporten.earlierResult}
                                    </TableHead>
                                    <TableCell className="hidden sm:table-cell">
                                        <KindBadge kind="eigenVermogen" />
                                    </TableCell>
                                    <TableCell className="text-right tabular-nums">
                                        {amount(earlierResult.debit)}
                                    </TableCell>
                                    <TableCell className="text-right tabular-nums">
                                        {amount(earlierResult.credit)}
                                    </TableCell>
                                </TableRow>
                            )}
                        </TableBody>
                        <TableFooter>
                            <TableRow>
                                <TableHead scope="row">{t.common.total}</TableHead>
                                <TableCell className="hidden sm:table-cell" />
                                <TableCell className="text-right tabular-nums">{money(total.debit)}</TableCell>
                                <TableCell className="text-right tabular-nums">{money(total.credit)}</TableCell>
                            </TableRow>
                        </TableFooter>
                    </Table>
                </CardContent>
            </Card>
        </Page>
    );
}
