// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link } from '@inertiajs/react';
import { Fragment } from 'react';

import { ExportMenu } from '@/components/export-menu';
import { BoekjaarSelect, type Boekjaren } from '@/components/boekjaar-select';
import { Page } from '@/components/page';
import { Badge } from '@/components/ui/badge';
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

interface Figures {
    baten: number;
    lasten: number;
    saldo: number;
}

interface Props {
    boekjaren: Boekjaren;
    kostenplaatsen: (Figures & {
        /** The heading of its range of a hundred, as "200 Commissies", when the vereniging names ranges. */
        group: string | null;
        id: number;
        number: string;
        name: string;
        active: boolean;
    })[];
    total: Figures;
}

/** Baten, lasten and saldo per kostenplaats in the boekjaar, as the server computed them; each opens its page. */
export default function Kostenplaatsen({ boekjaren, kostenplaatsen, total }: Props) {
    const t = useMessages();
    const { money } = useFormat();
    const year = boekjaren.list.find((boekjaar) => boekjaar.id === boekjaren.shown)?.label ?? '';
    const figures = (row: Figures) => (
        <>
            <TableCell className="text-right tabular-nums">{money(row.baten)}</TableCell>
            <TableCell className="text-right tabular-nums">{money(row.lasten)}</TableCell>
            <TableCell className="text-right tabular-nums">{money(row.saldo)}</TableCell>
        </>
    );

    return (
        <Page
            title={t.navigation.kostenplaatsRapport}
            crumbs={[{ label: t.navigation.rapporten }]}
            action={<ExportMenu href={`/rapporten/kostenplaatsen?boekjaar=${boekjaren.shown}`} />}
            filters={<BoekjaarSelect boekjaren={boekjaren} href="/rapporten/kostenplaatsen" />}
        >
            <Card>
                <CardContent>
                    <Table>
                        <TableCaption className="sr-only">
                            {t.rapporten.caption(t.navigation.kostenplaatsRapport, year)}
                        </TableCaption>
                        <TableHeader>
                            <TableRow>
                                <TableHead>{t.common.kostenplaats}</TableHead>
                                <TableHead className="text-right">{t.figures.baten}</TableHead>
                                <TableHead className="text-right">{t.figures.lasten}</TableHead>
                                <TableHead className="text-right">{t.figures.saldo}</TableHead>
                            </TableRow>
                        </TableHeader>
                        <TableBody>
                            {kostenplaatsen.map((row, index) => (
                                <Fragment key={row.id}>
                                    {row.group && row.group !== kostenplaatsen[index - 1]?.group && (
                                        <TableRow className="bg-muted/50 hover:bg-muted/50">
                                            <TableHead scope="colgroup" colSpan={4} className="font-semibold">
                                                {row.group}
                                            </TableHead>
                                        </TableRow>
                                    )}
                                    <TableRow>
                                        <TableHead scope="row" className="font-normal whitespace-normal">
                                            <Link
                                                href={`/rapporten/kostenplaatsen/${row.id}?boekjaar=${boekjaren.shown}`}
                                                className="underline-offset-4 hover:underline"
                                            >
                                                <span className="text-muted-foreground tabular-nums">{row.number}</span>{' '}
                                                {row.name}
                                            </Link>
                                            {!row.active && (
                                                <Badge variant="outline" className="ml-2 font-normal">
                                                    {t.kostenplaatsen.inactive}
                                                </Badge>
                                            )}
                                        </TableHead>
                                        {figures(row)}
                                    </TableRow>
                                </Fragment>
                            ))}
                        </TableBody>
                        <TableFooter>
                            <TableRow>
                                <TableHead scope="row">{t.common.total}</TableHead>
                                {figures(total)}
                            </TableRow>
                        </TableFooter>
                    </Table>
                </CardContent>
            </Card>
        </Page>
    );
}
