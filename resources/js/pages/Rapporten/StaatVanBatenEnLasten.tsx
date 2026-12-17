// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { AccountLink } from '@/components/account-link';
import { ExportMenu } from '@/components/export-menu';
import { BoekjaarSelect, type Boekjaren } from '@/components/boekjaar-select';
import { Page } from '@/components/page';
import { PriorHeading, type Prior, type ReportGroup, ReportGroups } from '@/components/report-groups';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableRow } from '@/components/ui/table';
import { useFormat, useMessages } from '@/lang';

interface Props {
    boekjaren: Boekjaren;
    baten: ReportGroup[];
    lasten: ReportGroup[];
    totals: {
        baten: number;
        lasten: number;
        result: number;
        previous: { baten: number; lasten: number; result: number } | null;
    };
    prior: Prior;
    /** What the boekjaar moved from the result onto each reserve: an addition positive, a withdrawal negative. */
    bestemming: { id: number; number: string; name: string; cents: number }[];
}

/** The baten and the lasten of the boekjaar per account under their RGS category, their totals, the result and the resultaatbestemming, as the server computed them. */
export default function StaatVanBatenEnLasten({ boekjaren, baten, lasten, totals, prior, bestemming }: Props) {
    const t = useMessages();
    const { money } = useFormat();
    const year = boekjaren.list.find((boekjaar) => boekjaar.id === boekjaren.shown)?.label ?? '';

    return (
        <Page
            title={t.navigation.resultaat}
            crumbs={[{ label: t.navigation.rapporten }]}
            action={<ExportMenu href={`/rapporten/staat-van-baten-en-lasten?boekjaar=${boekjaren.shown}`} />}
            filters={<BoekjaarSelect boekjaren={boekjaren} href="/rapporten/staat-van-baten-en-lasten" />}
        >
            <div className="grid gap-6 xl:grid-cols-2">
                <ReportGroups
                    title={t.rapporten.baten}
                    year={year}
                    boekjaar={boekjaren.shown}
                    groups={baten}
                    total={totals.baten}
                    prior={prior}
                    previousTotal={totals.previous?.baten ?? null}
                />
                <ReportGroups
                    title={t.rapporten.lasten}
                    year={year}
                    boekjaar={boekjaren.shown}
                    groups={lasten}
                    total={totals.lasten}
                    prior={prior}
                    previousTotal={totals.previous?.lasten ?? null}
                />
                <Card className="xl:col-span-2">
                    <CardHeader className="flex flex-row flex-wrap items-center justify-between gap-2">
                        <CardTitle>
                            <h2>{t.rapporten.result}</h2>
                        </CardTitle>
                        <dl className="flex gap-6 tabular-nums">
                            <div>
                                <dt className="text-sm text-muted-foreground">{year}</dt>
                                <dd className="text-xl font-semibold">{money(totals.result)}</dd>
                            </div>
                            <div>
                                <dt className="text-sm text-muted-foreground">
                                    <PriorHeading prior={prior} />
                                </dt>
                                <dd>{totals.previous ? money(totals.previous.result) : ''}</dd>
                            </div>
                        </dl>
                    </CardHeader>
                    {bestemming.length > 0 && (
                        <CardContent>
                            <Table>
                                <TableCaption className="text-left font-medium text-foreground caption-top">
                                    {t.rapporten.resultaatbestemming}
                                </TableCaption>
                                <TableBody>
                                    {bestemming.map((line) => (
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
                                            <TableCell className="text-right tabular-nums">
                                                {money(line.cents)}
                                            </TableCell>
                                        </TableRow>
                                    ))}
                                </TableBody>
                            </Table>
                        </CardContent>
                    )}
                </Card>
            </div>
        </Page>
    );
}
