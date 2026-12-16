// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { Head, usePage } from '@inertiajs/react';

import { Badge } from '@/components/ui/badge';
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';

// The look of a home page after shadcn/ui block dashboard-01 (figure cards and a table), with
// synthetic figures, for the screenshots and the axe scan. What the real home page shows is #126.
export default function Home() {
    const { locale } = usePage().props;
    const euros = new Intl.NumberFormat(locale, { style: 'currency', currency: 'EUR' });
    const day = new Intl.DateTimeFormat(locale, { dateStyle: 'short', timeZone: 'UTC' });
    const figures = [
        { label: 'Bank', cents: 1234567, note: 'Afschrift tot 28-02-2026' },
        { label: 'Kas', cents: 23050, note: 'Geteld op 01-03-2026' },
        { label: 'Resultaat boekjaar', cents: 125000, note: 'Boekjaar 2026' },
    ];
    const entries = [
        { date: '2026-03-02', description: 'Drukwerk almanak', kostenplaats: 'Almanakcommissie', cents: -1250 },
        { date: '2026-03-01', description: 'Contributie maart', kostenplaats: 'Algemeen', cents: 125000 },
    ];

    return (
        <>
            <Head title="Overzicht" />
            <h1 className="text-2xl font-semibold">Overzicht</h1>
            <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
                {figures.map((figure) => (
                    <Card key={figure.label}>
                        <CardHeader>
                            <CardDescription>{figure.label}</CardDescription>
                            <CardTitle className="text-2xl font-semibold tabular-nums">
                                {euros.format(figure.cents / 100)}
                            </CardTitle>
                            <CardDescription>{figure.note}</CardDescription>
                        </CardHeader>
                    </Card>
                ))}
                <Card>
                    <CardHeader>
                        <CardDescription>Te verwerken</CardDescription>
                        <CardTitle className="text-2xl font-semibold tabular-nums">7</CardTitle>
                        <CardAction>
                            <Badge variant="outline">Bankregels</Badge>
                        </CardAction>
                        <CardDescription>Uit het afschrift van februari</CardDescription>
                    </CardHeader>
                </Card>
            </div>
            <Card>
                <CardHeader>
                    <CardTitle id="laatste-boekingen">Laatste boekingen</CardTitle>
                </CardHeader>
                <CardContent>
                    <Table aria-labelledby="laatste-boekingen">
                        <TableHeader>
                            <TableRow>
                                <TableHead scope="col">Datum</TableHead>
                                <TableHead scope="col">Omschrijving</TableHead>
                                <TableHead scope="col">Kostenplaats</TableHead>
                                <TableHead scope="col" className="text-right">
                                    Bedrag
                                </TableHead>
                            </TableRow>
                        </TableHeader>
                        <TableBody>
                            {entries.map((entry) => (
                                <TableRow key={entry.date}>
                                    <TableCell>{day.format(new Date(entry.date))}</TableCell>
                                    <TableCell>{entry.description}</TableCell>
                                    <TableCell>{entry.kostenplaats}</TableCell>
                                    <TableCell className="text-right tabular-nums">
                                        {euros.format(entry.cents / 100)}
                                    </TableCell>
                                </TableRow>
                            ))}
                        </TableBody>
                    </Table>
                </CardContent>
            </Card>
        </>
    );
}
