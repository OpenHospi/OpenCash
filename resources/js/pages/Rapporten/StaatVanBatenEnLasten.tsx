// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Fragment } from 'react';

import { AccountLink } from '@/components/account-link';
import { ExportMenu } from '@/components/export-menu';
import { BoekjaarSelect, type Boekjaren } from '@/components/boekjaar-select';
import { Page } from '@/components/page';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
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

import type { AccountLine } from './Grootboek';

/** The accounts of one RGS category under its heading. */
interface Group {
    heading: string;
    lines: AccountLine[];
}

interface Props {
    boekjaren: Boekjaren;
    baten: Group[];
    lasten: Group[];
    totals: { baten: number; lasten: number; result: number };
}

/** The baten and the lasten of the boekjaar per account under their RGS category, their totals and the result, as the server computed them. */
export default function StaatVanBatenEnLasten({ boekjaren, baten, lasten, totals }: Props) {
    const t = useMessages();
    const { money } = useFormat();
    const year = boekjaren.list.find((boekjaar) => boekjaar.id === boekjaren.shown)?.label ?? '';
    const side = (title: string, groups: Group[], total: number) => (
        <Card>
            <CardContent>
                <Table>
                    <TableCaption className="sr-only">{t.rapporten.caption(title, year)}</TableCaption>
                    <TableHeader>
                        <TableRow>
                            <TableHead>{title}</TableHead>
                            <TableHead className="text-right">{year}</TableHead>
                        </TableRow>
                    </TableHeader>
                    <TableBody>
                        {groups.map((group) => (
                            <Fragment key={group.heading}>
                                <TableRow className="bg-muted/50 hover:bg-muted/50">
                                    <TableHead scope="colgroup" colSpan={2} className="font-semibold">
                                        {group.heading}
                                    </TableHead>
                                </TableRow>
                                {group.lines.map((line) => (
                                    <TableRow key={line.id}>
                                        <TableHead
                                            scope="row"
                                            className="font-normal whitespace-normal hyphens-auto max-sm:wrap-anywhere"
                                        >
                                            <AccountLink
                                                number={line.number}
                                                name={line.name}
                                                href={`/rapporten/grootboek/${line.id}?boekjaar=${boekjaren.shown}`}
                                            />
                                        </TableHead>
                                        <TableCell className="text-right tabular-nums">{money(line.cents)}</TableCell>
                                    </TableRow>
                                ))}
                            </Fragment>
                        ))}
                    </TableBody>
                    <TableFooter>
                        <TableRow>
                            <TableHead scope="row">{t.common.total}</TableHead>
                            <TableCell className="text-right tabular-nums">{money(total)}</TableCell>
                        </TableRow>
                    </TableFooter>
                </Table>
            </CardContent>
        </Card>
    );

    return (
        <Page
            title={t.navigation.resultaat}
            crumbs={[{ label: t.navigation.rapporten }]}
            action={<ExportMenu href={`/rapporten/staat-van-baten-en-lasten?boekjaar=${boekjaren.shown}`} />}
            filters={<BoekjaarSelect boekjaren={boekjaren} href="/rapporten/staat-van-baten-en-lasten" />}
        >
            <div className="grid gap-6 xl:grid-cols-2">
                {side(t.rapporten.baten, baten, totals.baten)}
                {side(t.rapporten.lasten, lasten, totals.lasten)}
                <Card className="xl:col-span-2">
                    <CardHeader className="flex flex-row flex-wrap items-center justify-between gap-2">
                        <CardTitle>
                            <h2>{t.rapporten.result}</h2>
                        </CardTitle>
                        <p className="text-xl font-semibold tabular-nums">{money(totals.result)}</p>
                    </CardHeader>
                </Card>
            </div>
        </Page>
    );
}
