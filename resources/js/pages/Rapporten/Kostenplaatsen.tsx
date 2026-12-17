// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link } from '@inertiajs/react';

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
    kostenplaatsen: (Figures & { id: number; number: string; name: string; active: boolean })[];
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
                            {kostenplaatsen.map((row) => (
                                <TableRow key={row.id}>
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
