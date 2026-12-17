// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, router } from '@inertiajs/react';
import { XIcon } from 'lucide-react';

import { AccountLink, type AccountKind, KindBadge } from '@/components/account-link';
import { type BudgetData, BudgetReport, type BudgetVersion, VersionSelect } from '@/components/budget-report';
import { ExportMenu } from '@/components/export-menu';
import { BoekjaarSelect } from '@/components/boekjaar-select';
import { Page } from '@/components/page';
import { Button, buttonVariants } from '@/components/ui/button';
import { Card, CardAction, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, FieldLabel } from '@/components/ui/field';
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
          data: {
              baten: Line[];
              batenTotal: { cents: number; previous: number };
              lasten: Line[];
              lastenTotal: { cents: number; previous: number };
              result: { cents: number; previous: number };
          };
      }
    | {
          report: 'kostenplaatsen';
          data: BudgetData & { version: string; versions: BudgetVersion[]; shown: BudgetVersion[] };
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
    sections: { section: `${keyof Messages['rapporten']['sections']}`; rows: BtwRow[] }[];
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
            action={<ExportMenu />}
            filters={
                props.report === 'btw' ? (
                    <TijdvakSelect tijdvak={props.data.tijdvak} tijdvakken={props.data.tijdvakken} />
                ) : (
                    <>
                        <BoekjaarSelect boekjaren={props.boekjaren} />
                        {props.report === 'kostenplaatsen' && (
                            <VersionSelect
                                versions={props.data.versions}
                                value={props.data.version}
                                onChange={(versie) => router.reload({ data: { versie }, only: ['data'] })}
                            />
                        )}
                    </>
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
        <Table stickyColumn>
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
                        <TableHead
                            scope="row"
                            className="font-normal whitespace-normal hyphens-auto max-sm:wrap-anywhere"
                        >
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
                            <Table stickyColumn>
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
                                            <TableHead
                                                scope="row"
                                                className="font-normal whitespace-normal hyphens-auto max-sm:wrap-anywhere"
                                            >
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
                            {comparative(t.rapporten.baten, props.data.baten, props.data.batenTotal)}
                        </CardContent>
                    </Card>
                    <Card>
                        <CardContent>
                            {comparative(t.rapporten.lasten, props.data.lasten, props.data.lastenTotal)}
                        </CardContent>
                    </Card>
                    <Card className="xl:col-span-2">
                        <CardHeader className="flex flex-row flex-wrap items-center justify-between gap-2">
                            <CardTitle>{t.rapporten.result}</CardTitle>
                            <dl className="flex gap-6 tabular-nums">
                                <div>
                                    <dt className="text-sm text-muted-foreground">{year}</dt>
                                    <dd className="text-xl font-semibold">{money(props.data.result.cents)}</dd>
                                </div>
                                <div>
                                    <dt className="text-sm text-muted-foreground">{previousYear}</dt>
                                    <dd>{money(props.data.result.previous)}</dd>
                                </div>
                            </dl>
                        </CardHeader>
                    </Card>
                </div>
            );
        case 'kostenplaatsen':
            return <BudgetReport data={props.data} versions={props.data.shown} year={year} />;
        case 'btw':
            return <Btw {...props.data} />;
    }
}

/** Picks the btw tijdvak; the server sends its figures. */
function TijdvakSelect({ tijdvak, tijdvakken }: { tijdvak: string; tijdvakken: string[] }) {
    const t = useMessages();
    const items = tijdvakken.map((value) => ({ value, label: value }));
    return (
        <Field orientation="horizontal" className="w-auto">
            <FieldLabel htmlFor="tijdvak" className="flex-none">
                {t.rapporten.tijdvak}
            </FieldLabel>
            <Select
                items={items}
                value={tijdvak}
                onValueChange={(value: string | null) =>
                    value && router.get('/_fixtures/rapporten/btw', { tijdvak: value }, { preserveScroll: true })
                }
            >
                <SelectTrigger id="tijdvak" className="w-36">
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
        </Field>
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
                    <Table stickyColumn>
                        <TableCaption className="sr-only">{r.caption(t.navigation.btw, tijdvak)}</TableCaption>
                        <TableHeader>
                            <TableRow>
                                <TableHead scope="col" className="hidden w-12 sm:table-cell">
                                    {r.rubriek}
                                </TableHead>
                                <TableHead scope="col">
                                    <span className="sm:hidden">{r.rubriek}</span>
                                    <span className="sr-only max-sm:hidden">{t.common.description}</span>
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
                                    <TableHead scope="colgroup" colSpan={4} className="font-medium whitespace-normal">
                                        <span className="tabular-nums">{section}</span> {r.sections[section]}
                                    </TableHead>
                                </TableRow>
                                {rows.map((row) => (
                                    <TableRow key={row.rubriek}>
                                        <TableCell className="hidden text-muted-foreground tabular-nums sm:table-cell">
                                            {row.rubriek}
                                        </TableCell>
                                        <TableHead
                                            scope="row"
                                            className="font-normal whitespace-normal hyphens-auto max-sm:wrap-anywhere"
                                        >
                                            <span className="text-muted-foreground tabular-nums sm:hidden">
                                                {row.rubriek}{' '}
                                            </span>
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
                                <TableCell className="hidden sm:table-cell" />
                                <TableHead scope="row" className="whitespace-normal">
                                    {r.totalBtw}
                                </TableHead>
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
                        <Table stickyColumn>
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
                                        <TableHead
                                            scope="row"
                                            className="font-normal whitespace-normal hyphens-auto max-sm:wrap-anywhere"
                                        >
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
