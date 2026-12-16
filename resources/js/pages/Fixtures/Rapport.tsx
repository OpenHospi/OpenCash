// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { Link, router } from '@inertiajs/react';
import { ChevronRightIcon, CircleAlertIcon, XIcon } from 'lucide-react';

import { AccountLink, type AccountKind, KindBadge } from '@/components/account-link';
import { type Subkostenplaats, SubkostenplaatsenTable } from '@/components/subkostenplaatsen-table';
import { BoekjaarSelect } from '@/components/boekjaar-select';
import { Page } from '@/components/page';
import { Badge } from '@/components/ui/badge';
import { Button, buttonVariants } from '@/components/ui/button';
import { Card, CardAction, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from '@/components/ui/collapsible';
import { Progress } from '@/components/ui/progress';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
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
interface KostenplaatsRow {
    number: string;
    kostenplaats: string;
    active: boolean;
    previous: number;
    href: string;
    subkostenplaatsen: Subkostenplaats[] | null;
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
          report: 'kostenplaatsen';
          data: {
              rows: KostenplaatsRow[];
              total: { budget: number; booked: number; left: number; previous: number };
          };
      }
    | {
          report: 'btw';
          data: BtwData;
      };

type Rubriek = keyof Messages['rapporten']['rubrieken'];

/** One rubriek of the aangifte; null where the form has no field, `href` where lines lie behind it. */
interface BtwRow {
    rubriek: Rubriek;
    base: number | null;
    btw: number | null;
    href: string | null;
}

interface BtwData {
    tijdvak: string;
    tijdvakken: string[];
    sections: { section: keyof Messages['rapporten']['sections']; rows: BtwRow[] }[];
    total: number;
    drill: {
        rubriek: Rubriek;
        back: string;
        lines: { date: string; number: string; description: string; account: string; base: number; btw: number }[];
    } | null;
}

type Props = Report & { boekjaren: string[]; filter: keyof Messages['rapporten']['filters'] | null };

/** Renders one report of the boekjaar as the server computed it. */
export default function Rapport(props: Props) {
    const t = useMessages();
    const titles = {
        grootboek: t.navigation.grootboek,
        saldibalans: t.navigation.saldibalans,
        balans: t.navigation.balans,
        resultaat: t.navigation.resultaat,
        kostenplaatsen: t.navigation.kostenplaatsRapport,
        btw: t.navigation.btw,
    };

    return (
        <Page
            title={titles[props.report]}
            crumbs={[{ label: t.navigation.rapporten }]}
            line={props.report === 'btw' ? t.rapporten.reportOnly : undefined}
            action={
                props.report === 'btw' ? (
                    <TijdvakSelect tijdvak={props.data.tijdvak} tijdvakken={props.data.tijdvakken} />
                ) : (
                    <BoekjaarSelect boekjaren={props.boekjaren} />
                )
            }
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
                            <AccountLink number={line.number} name={line.name} />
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
                            <AccountLink number={line.number} name={line.name} />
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
                                                <AccountLink number={row.number} name={row.name} />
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
        case 'kostenplaatsen':
            return (
                <Card>
                    <CardContent>
                        <Table>
                            <TableCaption className="sr-only">{t.begroting.caption(year)}</TableCaption>
                            <TableHeader>
                                <TableRow>
                                    <TableHead>{t.common.kostenplaats}</TableHead>
                                    <TableHead className="text-right">{t.begroting.budget}</TableHead>
                                    <TableHead className="text-right">{t.begroting.booked}</TableHead>
                                    <TableHead className="text-right">{t.begroting.left}</TableHead>
                                    <TableHead className="text-right text-muted-foreground">
                                        {t.begroting.bookedIn(previousYear)}
                                    </TableHead>
                                    <TableHead className="hidden w-48 md:table-cell">
                                        <span className="sr-only">{t.common.status}</span>
                                    </TableHead>
                                </TableRow>
                            </TableHeader>
                            {props.data.rows.map((row) => (
                                <KostenplaatsRows key={row.kostenplaats} row={row} />
                            ))}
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
                                    <TableCell className="text-right text-muted-foreground tabular-nums">
                                        {money(props.data.total.previous)}
                                    </TableCell>
                                    <TableCell className="hidden md:table-cell" />
                                </TableRow>
                            </TableFooter>
                        </Table>
                    </CardContent>
                </Card>
            );
        case 'btw':
            return <Btw {...props.data} />;
    }
}

/** Picks the btw tijdvak; the server sends its figures. */
function TijdvakSelect({ tijdvak, tijdvakken }: { tijdvak: string; tijdvakken: string[] }) {
    const t = useMessages();
    const items = tijdvakken.map((value) => ({ value, label: value }));
    return (
        <Select
            items={items}
            value={tijdvak}
            onValueChange={(value: string | null) =>
                value && router.get('/_fixtures/rapporten/btw', { tijdvak: value }, { preserveScroll: true })
            }
        >
            <SelectTrigger aria-label={t.rapporten.tijdvak} className="w-36">
                <SelectValue />
            </SelectTrigger>
            <SelectContent>
                {items.map((item) => (
                    <SelectItem key={item.value} value={item.value}>
                        {item.label}
                    </SelectItem>
                ))}
            </SelectContent>
        </Select>
    );
}

/** The aangifte omzetbelasting of one tijdvak, laid out like the form, each figure opening its lines. */
function Btw({ tijdvak, sections, total, drill }: BtwData) {
    const t = useMessages();
    const r = t.rapporten;
    const { money, date } = useFormat();
    // The form shows 0 in an empty rubriek; a field the form does not have stays blank.
    const figure = (row: BtwRow, cents: number | null) =>
        cents === null ? null : cents === 0 ? (
            '0'
        ) : row.href ? (
            <Link
                href={row.href}
                aria-label={`${money(cents)}, ${r.openRubriek(row.rubriek)}`}
                className="underline-offset-4 hover:underline"
            >
                {money(cents)}
            </Link>
        ) : (
            money(cents)
        );

    return (
        <div className="flex flex-col gap-6">
            <Card>
                <CardContent>
                    <Table>
                        <TableCaption className="sr-only">{r.caption(t.navigation.btw, tijdvak)}</TableCaption>
                        <TableHeader>
                            <TableRow>
                                <TableHead scope="col" className="w-12">
                                    {r.rubriek}
                                </TableHead>
                                <TableHead scope="col">
                                    <span className="sr-only">{t.common.description}</span>
                                </TableHead>
                                <TableHead scope="col" className="text-right">
                                    {r.base}
                                </TableHead>
                                <TableHead scope="col" className="text-right">
                                    {r.btw}
                                </TableHead>
                            </TableRow>
                        </TableHeader>
                        {sections.map(({ section, rows }) => (
                            <TableBody key={section}>
                                <TableRow className="bg-muted/50 hover:bg-muted/50">
                                    <TableHead scope="colgroup" colSpan={4} className="font-medium">
                                        <span className="tabular-nums">{section}</span> {r.sections[section]}
                                    </TableHead>
                                </TableRow>
                                {rows.map((row) => (
                                    <TableRow key={row.rubriek}>
                                        <TableCell className="text-muted-foreground tabular-nums">
                                            {row.rubriek}
                                        </TableCell>
                                        <TableHead scope="row" className="font-normal whitespace-normal">
                                            {r.rubrieken[row.rubriek]}
                                        </TableHead>
                                        <TableCell className="text-right tabular-nums">
                                            {figure(row, row.base)}
                                        </TableCell>
                                        <TableCell className="text-right tabular-nums">
                                            {figure(row, row.btw)}
                                        </TableCell>
                                    </TableRow>
                                ))}
                            </TableBody>
                        ))}
                        <TableFooter>
                            <TableRow>
                                <TableCell />
                                <TableHead scope="row">{r.totalBtw}</TableHead>
                                <TableCell />
                                <TableCell className="text-right font-medium tabular-nums">
                                    {total === 0 ? '0' : money(total)}
                                </TableCell>
                            </TableRow>
                        </TableFooter>
                    </Table>
                </CardContent>
            </Card>
            {drill && (
                <Card>
                    <CardHeader>
                        <CardTitle>
                            <h2>{r.rubriekLines(drill.rubriek)}</h2>
                        </CardTitle>
                        <CardAction>
                            <Link href={drill.back} className={buttonVariants({ variant: 'outline', size: 'sm' })}>
                                {r.allRubrieken}
                            </Link>
                        </CardAction>
                    </CardHeader>
                    <CardContent>
                        <Table>
                            <TableCaption className="sr-only">{r.rubriekLines(drill.rubriek)}</TableCaption>
                            <TableHeader>
                                <TableRow>
                                    <TableHead scope="col">{t.common.date}</TableHead>
                                    <TableHead scope="col">{t.common.description}</TableHead>
                                    <TableHead scope="col">{r.account}</TableHead>
                                    <TableHead scope="col" className="text-right">
                                        {r.base}
                                    </TableHead>
                                    <TableHead scope="col" className="text-right">
                                        {r.btw}
                                    </TableHead>
                                </TableRow>
                            </TableHeader>
                            <TableBody>
                                {drill.lines.map((line) => (
                                    <TableRow key={`${line.number}-${line.account}`}>
                                        <TableCell className="tabular-nums">{date(line.date)}</TableCell>
                                        <TableHead scope="row" className="font-normal whitespace-normal">
                                            {line.description}
                                            <span className="block text-xs text-muted-foreground tabular-nums">
                                                {line.number}
                                            </span>
                                        </TableHead>
                                        <TableCell>{line.account}</TableCell>
                                        <TableCell className="text-right tabular-nums">{money(line.base)}</TableCell>
                                        <TableCell className="text-right tabular-nums">{money(line.btw)}</TableCell>
                                    </TableRow>
                                ))}
                            </TableBody>
                        </Table>
                    </CardContent>
                </Card>
            )}
        </div>
    );
}

/** One kostenplaats of the report, which opens to baten, lasten and saldo per subkostenplaats. */
function KostenplaatsRows({ row }: { row: KostenplaatsRow }) {
    const t = useMessages();
    const { money } = useFormat();

    return (
        <Collapsible render={<TableBody />}>
            <TableRow>
                <TableHead scope="row" className="font-normal whitespace-normal">
                    <div className="flex items-center gap-1">
                        {row.subkostenplaatsen ? (
                            <CollapsibleTrigger
                                render={
                                    <Button
                                        variant="ghost"
                                        size="icon-sm"
                                        aria-label={t.subkostenplaatsen.show(row.kostenplaats)}
                                        className="group/trigger"
                                    />
                                }
                            >
                                <ChevronRightIcon className="transition-transform group-data-panel-open/trigger:rotate-90" />
                            </CollapsibleTrigger>
                        ) : (
                            <span className="size-8 shrink-0" />
                        )}
                        <Link href={row.href} className="underline-offset-4 hover:underline">
                            <span className="text-muted-foreground tabular-nums">{row.number}</span> {row.kostenplaats}
                        </Link>
                        {!row.active && (
                            <Badge variant="outline" className="ml-1">
                                {t.kostenplaatsen.inactive}
                            </Badge>
                        )}
                    </div>
                </TableHead>
                <TableCell className="text-right tabular-nums">{money(row.budget)}</TableCell>
                <TableCell className="text-right tabular-nums">{money(row.booked)}</TableCell>
                <TableCell className="text-right tabular-nums">{money(row.left)}</TableCell>
                <TableCell className="text-right text-muted-foreground tabular-nums">{money(row.previous)}</TableCell>
                <TableCell className="hidden md:table-cell">
                    {!row.active ? null : row.percent > 100 ? (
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
                            <span className="text-xs text-muted-foreground tabular-nums">{row.percent}%</span>
                        </div>
                    )}
                </TableCell>
            </TableRow>
            {row.subkostenplaatsen && (
                <CollapsibleContent render={<TableRow />}>
                    <TableCell colSpan={6} className="bg-muted/50 py-3 pl-11">
                        <SubkostenplaatsenTable
                            kostenplaats={row.kostenplaats}
                            subkostenplaatsen={row.subkostenplaatsen}
                        />
                    </TableCell>
                </CollapsibleContent>
            )}
        </Collapsible>
    );
}
