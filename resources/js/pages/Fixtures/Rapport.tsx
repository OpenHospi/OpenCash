// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { Link } from '@inertiajs/react';
import { CircleAlertIcon, XIcon } from 'lucide-react';

import { AccountLink, type AccountKind, KindBadge } from '@/components/account-link';
import { BoekjaarSelect } from '@/components/boekjaar-select';
import { Page } from '@/components/page';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Progress } from '@/components/ui/progress';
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
import type { Messages } from '@/lang/nl';

interface Line {
    number: string;
    name: string;
    cents: number;
    previous: number;
}
interface Budgeted {
    number: string;
    name: string;
    budget: number;
    cents: number;
}
interface Totals {
    budget: number;
    cents: number;
}
interface CommissieRow {
    commissie: string;
    budget: number;
    booked: number;
    left: number;
    percent: number;
}

type Report =
    | { report: 'grootboek'; data: { groups: { kind: AccountKind; lines: Line[] }[] } }
    | {
          report: 'saldibalans';
          data: {
              rows: {
                  number: string;
                  name: string;
                  kind: AccountKind;
                  debit: number;
                  credit: number;
                  previous: number;
              }[];
              total: { debit: number; credit: number };
          };
      }
    | {
          report: 'balans';
          data: {
              activa: Line[];
              activaTotal: { cents: number; previous: number };
              passiva: Line[];
              passivaTotal: { cents: number; previous: number };
          };
      }
    | {
          report: 'resultaat';
          data: { baten: Budgeted[]; batenTotal: Totals; lasten: Budgeted[]; lastenTotal: Totals; result: Totals };
      }
    | {
          report: 'commissies';
          data: {
              rows: CommissieRow[];
              total?: { budget: number; booked: number; left: number };
              lines?: { date: string; description: string; cents: number }[] | null;
          };
      }
    | {
          report: 'btw';
          data: {
              periods: string[];
              rows: { rubriek: '1a' | '1b' | '5a' | '5b' | '5c'; base?: number; btw: number }[];
          };
      };

type Props = Report & { boekjaren: string[]; filter: keyof Messages['rapporten']['filters'] | null };

/** Renders one report of the boekjaar as the server computed it. */
export default function Rapport(props: Props) {
    const t = useMessages();
    const titles = {
        grootboek: t.navigation.grootboek,
        saldibalans: t.navigation.saldibalans,
        balans: t.navigation.balans,
        resultaat: t.navigation.resultaat,
        commissies: t.navigation.commissieRapport,
        btw: t.navigation.btw,
    };

    return (
        <Page
            title={titles[props.report]}
            crumbs={[{ label: t.navigation.rapporten }]}
            action={<BoekjaarSelect boekjaren={props.boekjaren} />}
        >
            <ReportBody {...props} />
        </Page>
    );
}

function ReportBody(props: Props) {
    const t = useMessages();
    const { money } = useFormat();
    const year = props.boekjaren[0] ?? '';
    const [previousYear = ''] = props.boekjaren.slice(1);

    const comparative = (title: string, lines: Line[], total?: { cents: number; previous: number }) => (
        <Table>
            <TableCaption className="sr-only">{t.rapporten.caption(title, year)}</TableCaption>
            <TableHeader>
                <TableRow>
                    <TableHead>{title}</TableHead>
                    <TableHead className="text-right">{year}</TableHead>
                    <TableHead className="text-right text-muted-foreground">{previousYear}</TableHead>
                </TableRow>
            </TableHeader>
            <TableBody>
                {lines.map((line) => (
                    <TableRow key={line.number}>
                        <TableHead scope="row" className="font-normal whitespace-normal">
                            <AccountLink number={line.number} name={line.name} row />
                        </TableHead>
                        <TableCell className="text-right tabular-nums">{money(line.cents)}</TableCell>
                        <TableCell className="text-right text-muted-foreground tabular-nums">
                            {money(line.previous)}
                        </TableCell>
                    </TableRow>
                ))}
            </TableBody>
            {total && (
                <TableFooter>
                    <TableRow>
                        <TableHead scope="row">{t.common.total}</TableHead>
                        <TableCell className="text-right tabular-nums">{money(total.cents)}</TableCell>
                        <TableCell className="text-right text-muted-foreground tabular-nums">
                            {money(total.previous)}
                        </TableCell>
                    </TableRow>
                </TableFooter>
            )}
        </Table>
    );

    const budgeted = (title: string, lines: Budgeted[], total: Totals) => (
        <Table>
            <TableCaption className="sr-only">{t.rapporten.caption(title, year)}</TableCaption>
            <TableHeader>
                <TableRow>
                    <TableHead>{title}</TableHead>
                    <TableHead className="text-right">{t.rapporten.budget}</TableHead>
                    <TableHead className="text-right">{t.rapporten.actual}</TableHead>
                </TableRow>
            </TableHeader>
            <TableBody>
                {lines.map((line) => (
                    <TableRow key={line.number}>
                        <TableHead scope="row" className="font-normal whitespace-normal">
                            <AccountLink number={line.number} name={line.name} row />
                        </TableHead>
                        <TableCell className="text-right text-muted-foreground tabular-nums">
                            {money(line.budget)}
                        </TableCell>
                        <TableCell className="text-right tabular-nums">{money(line.cents)}</TableCell>
                    </TableRow>
                ))}
            </TableBody>
            <TableFooter>
                <TableRow>
                    <TableHead scope="row">{t.common.total}</TableHead>
                    <TableCell className="text-right tabular-nums">{money(total.budget)}</TableCell>
                    <TableCell className="text-right tabular-nums">{money(total.cents)}</TableCell>
                </TableRow>
            </TableFooter>
        </Table>
    );

    switch (props.report) {
        case 'grootboek':
            return (
                <div className="flex flex-col gap-6">
                    {props.data.groups.map((group) => (
                        <Card key={group.kind}>
                            <CardContent>{comparative(t.kinds[group.kind], group.lines)}</CardContent>
                        </Card>
                    ))}
                </div>
            );
        case 'saldibalans':
            return (
                <>
                    {props.filter && (
                        <Button
                            variant="secondary"
                            size="sm"
                            className="self-start"
                            nativeButton={false}
                            aria-label={t.rapporten.clearFilter(t.rapporten.filters[props.filter])}
                            render={<Link href="/_fixtures/rapporten/saldibalans" />}
                        >
                            {t.rapporten.filters[props.filter]}
                            <XIcon data-icon="inline-end" />
                        </Button>
                    )}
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
                                        <TableHead className="hidden text-right text-muted-foreground md:table-cell">
                                            {previousYear}
                                        </TableHead>
                                    </TableRow>
                                </TableHeader>
                                <TableBody>
                                    {props.data.rows.map((row) => (
                                        <TableRow key={row.number}>
                                            <TableHead scope="row" className="font-normal whitespace-normal">
                                                <AccountLink number={row.number} name={row.name} row />
                                            </TableHead>
                                            <TableCell className="hidden sm:table-cell">
                                                <KindBadge kind={row.kind} />
                                            </TableCell>
                                            <TableCell className="text-right tabular-nums">
                                                {row.debit ? money(row.debit) : ''}
                                            </TableCell>
                                            <TableCell className="text-right tabular-nums">
                                                {row.credit ? money(row.credit) : ''}
                                            </TableCell>
                                            <TableCell className="hidden text-right text-muted-foreground tabular-nums md:table-cell">
                                                {money(row.previous)}
                                            </TableCell>
                                        </TableRow>
                                    ))}
                                </TableBody>
                                <TableFooter>
                                    <TableRow>
                                        <TableHead scope="row">{t.common.total}</TableHead>
                                        <TableCell className="hidden sm:table-cell" />
                                        <TableCell className="text-right tabular-nums">
                                            {money(props.data.total.debit)}
                                        </TableCell>
                                        <TableCell className="text-right tabular-nums">
                                            {money(props.data.total.credit)}
                                        </TableCell>
                                        <TableCell className="hidden md:table-cell" />
                                    </TableRow>
                                </TableFooter>
                            </Table>
                        </CardContent>
                    </Card>
                </>
            );
        case 'balans':
            return (
                <div className="grid gap-6 xl:grid-cols-2">
                    <Card>
                        <CardContent>
                            {comparative(t.rapporten.activa, props.data.activa, props.data.activaTotal)}
                        </CardContent>
                    </Card>
                    <Card>
                        <CardContent>
                            {comparative(t.rapporten.passiva, props.data.passiva, props.data.passivaTotal)}
                        </CardContent>
                    </Card>
                </div>
            );
        case 'resultaat':
            return (
                <div className="grid gap-6 xl:grid-cols-2">
                    <Card>
                        <CardContent>
                            {budgeted(t.rapporten.baten, props.data.baten, props.data.batenTotal)}
                        </CardContent>
                    </Card>
                    <Card>
                        <CardContent>
                            {budgeted(t.rapporten.lasten, props.data.lasten, props.data.lastenTotal)}
                        </CardContent>
                    </Card>
                    <Card className="xl:col-span-2">
                        <CardHeader className="flex flex-row flex-wrap items-center justify-between gap-2">
                            <CardTitle>{t.rapporten.result}</CardTitle>
                            <dl className="flex gap-6 tabular-nums">
                                <div>
                                    <dt className="text-sm text-muted-foreground">{t.rapporten.budget}</dt>
                                    <dd>{money(props.data.result.budget)}</dd>
                                </div>
                                <div>
                                    <dt className="text-sm text-muted-foreground">{t.rapporten.actual}</dt>
                                    <dd className="text-xl font-semibold">{money(props.data.result.cents)}</dd>
                                </div>
                            </dl>
                        </CardHeader>
                    </Card>
                </div>
            );
        case 'commissies':
            return (
                <div className="flex flex-col gap-6">
                    <Card>
                        <CardContent>
                            <Table>
                                <TableCaption className="sr-only">{t.begroting.caption(year)}</TableCaption>
                                <TableHeader>
                                    <TableRow>
                                        <TableHead>{t.common.commissie}</TableHead>
                                        <TableHead className="text-right">{t.begroting.budget}</TableHead>
                                        <TableHead className="text-right">{t.begroting.booked}</TableHead>
                                        <TableHead className="text-right">{t.begroting.left}</TableHead>
                                        <TableHead className="hidden w-48 md:table-cell">
                                            <span className="sr-only">{t.common.status}</span>
                                        </TableHead>
                                    </TableRow>
                                </TableHeader>
                                <TableBody>
                                    {props.data.rows.map((row) => (
                                        <TableRow key={row.commissie}>
                                            <TableHead scope="row" className="font-normal whitespace-normal">
                                                {row.commissie}
                                            </TableHead>
                                            <TableCell className="text-right tabular-nums">
                                                {money(row.budget)}
                                            </TableCell>
                                            <TableCell className="text-right tabular-nums">
                                                {money(row.booked)}
                                            </TableCell>
                                            <TableCell className="text-right tabular-nums">{money(row.left)}</TableCell>
                                            <TableCell className="hidden md:table-cell">
                                                {row.percent > 100 ? (
                                                    <Badge className="bg-brand-accent text-on-brand-accent">
                                                        <CircleAlertIcon />
                                                        {t.begroting.over}
                                                    </Badge>
                                                ) : (
                                                    <div className="flex items-center gap-2">
                                                        <Progress
                                                            value={row.percent}
                                                            aria-label={t.begroting.used(row.percent)}
                                                            className="flex-1"
                                                        />
                                                        <span className="text-xs text-muted-foreground tabular-nums">
                                                            {row.percent}%
                                                        </span>
                                                    </div>
                                                )}
                                            </TableCell>
                                        </TableRow>
                                    ))}
                                </TableBody>
                                {props.data.total && (
                                    <TableFooter>
                                        <TableRow>
                                            <TableHead scope="row">{t.common.total}</TableHead>
                                            <TableCell className="text-right tabular-nums">
                                                {money(props.data.total.budget)}
                                            </TableCell>
                                            <TableCell className="text-right tabular-nums">
                                                {money(props.data.total.booked)}
                                            </TableCell>
                                            <TableCell className="text-right tabular-nums">
                                                {money(props.data.total.left)}
                                            </TableCell>
                                            <TableCell className="hidden md:table-cell" />
                                        </TableRow>
                                    </TableFooter>
                                )}
                            </Table>
                        </CardContent>
                    </Card>
                    {props.data.lines && (
                        <Card>
                            <CardContent>
                                <Table>
                                    <TableCaption className="sr-only">{t.rapporten.ownLines}</TableCaption>
                                    <TableHeader>
                                        <TableRow>
                                            <TableHead>{t.common.date}</TableHead>
                                            <TableHead>{t.common.description}</TableHead>
                                            <TableHead className="text-right">{t.common.amount}</TableHead>
                                        </TableRow>
                                    </TableHeader>
                                    <TableBody>
                                        {props.data.lines.map((line) => (
                                            <TableRow key={`${line.date}-${line.description}`}>
                                                <TableCell className="tabular-nums">{line.date}</TableCell>
                                                <TableCell>{line.description}</TableCell>
                                                <TableCell className="text-right tabular-nums">
                                                    {money(line.cents)}
                                                </TableCell>
                                            </TableRow>
                                        ))}
                                    </TableBody>
                                </Table>
                            </CardContent>
                        </Card>
                    )}
                </div>
            );
        case 'btw':
            return (
                <Card>
                    <CardContent>
                        <Table>
                            <TableCaption className="sr-only">
                                {t.rapporten.caption(t.navigation.btw, props.data.periods[0] ?? '')}
                            </TableCaption>
                            <TableHeader>
                                <TableRow>
                                    <TableHead>{t.rapporten.rubriek}</TableHead>
                                    <TableHead className="text-right">{t.rapporten.base}</TableHead>
                                    <TableHead className="text-right">{t.rapporten.btw}</TableHead>
                                </TableRow>
                            </TableHeader>
                            <TableBody>
                                {props.data.rows.map((row) => (
                                    <TableRow key={row.rubriek}>
                                        <TableHead scope="row" className="font-normal whitespace-normal">
                                            <span className="text-xs text-muted-foreground tabular-nums">
                                                {row.rubriek}
                                            </span>{' '}
                                            {t.rapporten.rubrieken[row.rubriek]}
                                        </TableHead>
                                        <TableCell className="text-right tabular-nums">
                                            {row.base === undefined ? '' : money(row.base)}
                                        </TableCell>
                                        <TableCell className="text-right tabular-nums">{money(row.btw)}</TableCell>
                                    </TableRow>
                                ))}
                            </TableBody>
                        </Table>
                    </CardContent>
                </Card>
            );
    }
}
