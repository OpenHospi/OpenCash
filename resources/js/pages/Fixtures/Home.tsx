// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link } from '@inertiajs/react';
import { ChevronRightIcon, NotebookPenIcon, PlusIcon } from 'lucide-react';
import type { ReactNode } from 'react';

import { AccountLink, KindBadge, type AccountKind } from '@/components/account-link';
import { KvkExtractCard, type KvkExtractAsk } from '@/components/kvk-extract-card';
import { type TakeoverAsk, TakeoverNotice } from '@/components/takeover-notice';
import { Page } from '@/components/page';
import { Badge } from '@/components/ui/badge';
import { Button, buttonVariants } from '@/components/ui/button';
import {
    Card,
    CardAction,
    CardContent,
    CardDescription,
    CardFooter,
    CardHeader,
    CardTitle,
} from '@/components/ui/card';
import { Empty, EmptyContent, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle } from '@/components/ui/empty';
import { Item, ItemActions, ItemContent, ItemGroup, ItemTitle } from '@/components/ui/item';
import { Progress } from '@/components/ui/progress';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useFormat, useMessages } from '@/lang';
import type { Messages } from '@/lang/nl';

interface OwnDeclaraties {
    open: number;
    href: string;
}

type View =
    | {
          role: 'ledger';
          figures: {
              money: number;
              result: number;
              receivable: number;
              budget: { booked: number; total: number; percent: number };
          };
          todo: { href: string; kind: keyof Messages['home']['todoKinds']; count: number }[];
          commissies: { number: string; name: string; href: string; baten: number; lasten: number; saldo: number }[];
          entries: { number: string; date: string; description: string; kostenplaats: string; cents: number }[];
      }
    | {
          role: 'kascommissie';
          saldibalans: {
              rows: {
                  number: string;
                  name: string;
                  kind: AccountKind;
                  debit: number;
                  credit: number;
                  previous: number;
              }[];
          };
          contributie: { members: number; fee: number; expected: number; booked: number };
      }
    | { role: 'declaratieIndiener'; declaraties: OwnDeclaraties };

/** Shows the overview the server prepared for the signed-in person's role. */
export default function Home({
    boekjaar,
    view,
    kvkUittreksel,
    overname,
}: {
    boekjaar: string;
    view: View;
    kvkUittreksel: KvkExtractAsk | null;
    overname: TakeoverAsk | null;
}) {
    const t = useMessages();
    return (
        <Page title={t.navigation.overzicht} action={<Badge variant="outline">{boekjaar}</Badge>}>
            <TakeoverNotice ask={overname} />
            <KvkExtractCard ask={kvkUittreksel} />
            <Body view={view} />
        </Page>
    );
}

/** One key figure: a label, its value and a link to what makes it up; `children` stay on one short line under the value. */
function Figure({
    label,
    value,
    href,
    children,
}: {
    label: string;
    value: ReactNode;
    href?: string;
    children?: ReactNode;
}) {
    const t = useMessages();
    return (
        <Card className="@container/card">
            <CardHeader>
                <CardDescription>{label}</CardDescription>
                {href && (
                    <CardAction>
                        <Link
                            href={href}
                            aria-label={t.home.openFigure(label)}
                            className={buttonVariants({ variant: 'ghost', size: 'icon-sm' })}
                        >
                            <ChevronRightIcon />
                        </Link>
                    </CardAction>
                )}
                <CardTitle className="text-2xl font-semibold tabular-nums @[250px]/card:text-3xl">{value}</CardTitle>
                {children}
            </CardHeader>
        </Card>
    );
}

function DeclaratiesCard({ declaraties }: { declaraties: OwnDeclaraties }) {
    const t = useMessages();
    return (
        <Card>
            <CardHeader>
                <CardDescription>{t.overview.myDeclaraties}</CardDescription>
                <CardTitle className="text-2xl font-semibold tabular-nums">
                    {t.overview.open(declaraties.open)}
                </CardTitle>
                <CardAction>
                    <Button size="sm" nativeButton={false} render={<Link href={declaraties.href} />}>
                        <PlusIcon data-icon="inline-start" />
                        {t.home.newDeclaratie}
                    </Button>
                </CardAction>
            </CardHeader>
        </Card>
    );
}

function Body({ view }: { view: View }) {
    const t = useMessages();
    const { date, money } = useFormat();

    switch (view.role) {
        case 'ledger': {
            const { figures, todo, commissies, entries } = view;
            if (entries.length === 0) {
                return (
                    <Empty className="border border-dashed">
                        <EmptyHeader>
                            <EmptyMedia variant="icon">
                                <NotebookPenIcon />
                            </EmptyMedia>
                            <EmptyTitle>{t.overview.emptyTitle}</EmptyTitle>
                            <EmptyDescription>{t.overview.emptyLine}</EmptyDescription>
                        </EmptyHeader>
                        <EmptyContent>
                            <Button nativeButton={false} render={<Link href="/_fixtures/boekingen/nieuw" />}>
                                <PlusIcon data-icon="inline-start" />
                                {t.boekingen.new}
                            </Button>
                        </EmptyContent>
                    </Empty>
                );
            }
            return (
                <>
                    <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
                        <Figure
                            label={t.home.money}
                            value={money(figures.money)}
                            href="/_fixtures/rekening?nummer=1100"
                        />
                        <Figure
                            label={t.home.result}
                            value={money(figures.result)}
                            href="/_fixtures/rapporten/resultaat"
                        />
                        <Figure
                            label={t.home.receivable}
                            value={money(figures.receivable)}
                            href="/_fixtures/rapporten/saldibalans?rekeningen=debiteuren"
                        />
                        <Figure
                            label={t.home.budget}
                            value={money(figures.budget.booked)}
                            href="/_fixtures/rapporten/kostenplaatsen"
                        >
                            <p className="col-span-full text-sm text-muted-foreground tabular-nums">
                                {t.home.budgetOf(money(figures.budget.total))}
                            </p>
                            <Progress
                                value={figures.budget.percent}
                                aria-label={t.begroting.used(figures.budget.percent)}
                                className="col-span-full mt-1 w-full"
                            />
                        </Figure>
                    </div>
                    {commissies.length > 0 && (
                        <section aria-labelledby="commissies" className="flex flex-col gap-3">
                            <h2 id="commissies" className="font-medium">
                                {t.home.commissies}
                            </h2>
                            <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
                                {commissies.map((commissie) => (
                                    <Card key={commissie.name} className="@container/card">
                                        <CardHeader>
                                            <CardDescription>
                                                <span className="tabular-nums">{commissie.number}</span>{' '}
                                                {commissie.name}
                                            </CardDescription>
                                            <CardTitle className="text-2xl font-semibold tabular-nums">
                                                {money(commissie.saldo)}
                                            </CardTitle>
                                            <CardAction>
                                                <Link
                                                    href={commissie.href}
                                                    aria-label={t.home.openKostenplaats(commissie.name)}
                                                    className={buttonVariants({ variant: 'ghost', size: 'icon-sm' })}
                                                >
                                                    <ChevronRightIcon />
                                                </Link>
                                            </CardAction>
                                        </CardHeader>
                                        <CardFooter>
                                            <dl className="grid w-full grid-cols-2 gap-2 text-sm">
                                                <div>
                                                    <dt className="text-muted-foreground">{t.figures.baten}</dt>
                                                    <dd className="tabular-nums">{money(commissie.baten)}</dd>
                                                </div>
                                                <div>
                                                    <dt className="text-muted-foreground">{t.figures.lasten}</dt>
                                                    <dd className="tabular-nums">{money(commissie.lasten)}</dd>
                                                </div>
                                            </dl>
                                        </CardFooter>
                                    </Card>
                                ))}
                            </div>
                        </section>
                    )}
                    <div className="grid items-start gap-4 xl:grid-cols-[minmax(0,1fr)_minmax(0,2fr)]">
                        {todo.length > 0 && (
                            <Card>
                                <CardHeader>
                                    <CardTitle>
                                        <h2>{t.home.todo}</h2>
                                    </CardTitle>
                                </CardHeader>
                                <CardContent>
                                    <ItemGroup className="gap-2">
                                        {todo.map((item) => (
                                            <Item
                                                key={item.kind}
                                                variant="outline"
                                                size="sm"
                                                render={<Link href={item.href} />}
                                            >
                                                <ItemContent>
                                                    <ItemTitle>{t.home.todoKinds[item.kind](item.count)}</ItemTitle>
                                                </ItemContent>
                                                <ItemActions>
                                                    <ChevronRightIcon className="size-4" />
                                                </ItemActions>
                                            </Item>
                                        ))}
                                    </ItemGroup>
                                </CardContent>
                            </Card>
                        )}
                        <Card className={todo.length === 0 ? 'xl:col-span-2' : undefined}>
                            <CardHeader>
                                <CardTitle id="laatste-boekingen">
                                    <h2>{t.home.lastEntries}</h2>
                                </CardTitle>
                                <CardAction>
                                    <Button
                                        variant="ghost"
                                        size="sm"
                                        nativeButton={false}
                                        render={<Link href="/_fixtures/boekingen" />}
                                    >
                                        {t.home.allEntries}
                                    </Button>
                                </CardAction>
                            </CardHeader>
                            <CardContent>
                                <Table aria-labelledby="laatste-boekingen">
                                    <TableHeader>
                                        <TableRow>
                                            <TableHead scope="col">{t.common.date}</TableHead>
                                            <TableHead scope="col">{t.common.description}</TableHead>
                                            <TableHead scope="col" className="hidden md:table-cell">
                                                {t.common.kostenplaats}
                                            </TableHead>
                                            <TableHead scope="col" className="text-right">
                                                {t.common.amount}
                                            </TableHead>
                                        </TableRow>
                                    </TableHeader>
                                    <TableBody>
                                        {entries.map((entry) => (
                                            <TableRow key={entry.number}>
                                                <TableCell className="tabular-nums">{date(entry.date)}</TableCell>
                                                <TableCell className="whitespace-normal">
                                                    <Link
                                                        href={`/_fixtures/boekingen/${entry.number}`}
                                                        className="underline-offset-4 hover:underline"
                                                    >
                                                        {entry.description}
                                                    </Link>
                                                </TableCell>
                                                <TableCell className="hidden md:table-cell">
                                                    {entry.kostenplaats}
                                                </TableCell>
                                                <TableCell className="text-right tabular-nums">
                                                    {money(entry.cents)}
                                                </TableCell>
                                            </TableRow>
                                        ))}
                                    </TableBody>
                                </Table>
                            </CardContent>
                        </Card>
                    </div>
                </>
            );
        }
        case 'kascommissie':
            return (
                <>
                    <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
                        <Figure
                            label={t.home.contributie}
                            value={money(view.contributie.booked)}
                            href="/_fixtures/rekening?nummer=8000"
                        >
                            <span className="text-muted-foreground">
                                {t.home.contributieLine(view.contributie.members, money(view.contributie.fee))} ·{' '}
                                {t.home.expected} {money(view.contributie.expected)}
                            </span>
                        </Figure>
                    </div>
                    <Card>
                        <CardHeader>
                            <CardTitle id="saldibalans">{t.navigation.saldibalans}</CardTitle>
                            <CardAction>
                                <Button
                                    variant="ghost"
                                    size="sm"
                                    nativeButton={false}
                                    render={<Link href="/_fixtures/boekingen" />}
                                >
                                    {t.home.allEntries}
                                </Button>
                            </CardAction>
                        </CardHeader>
                        <CardContent>
                            <Table aria-labelledby="saldibalans">
                                <TableCaption className="sr-only">{t.navigation.saldibalans}</TableCaption>
                                <TableHeader>
                                    <TableRow>
                                        <TableHead scope="col">{t.rapporten.account}</TableHead>
                                        <TableHead scope="col" className="hidden sm:table-cell">
                                            {t.rapporten.kind}
                                        </TableHead>
                                        <TableHead scope="col" className="text-right">
                                            {t.rapporten.debit}
                                        </TableHead>
                                        <TableHead scope="col" className="text-right">
                                            {t.rapporten.credit}
                                        </TableHead>
                                        <TableHead scope="col" className="hidden text-right md:table-cell">
                                            {t.rapporten.previous}
                                        </TableHead>
                                    </TableRow>
                                </TableHeader>
                                <TableBody>
                                    {view.saldibalans.rows.map((row) => (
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
                            </Table>
                        </CardContent>
                    </Card>
                </>
            );
        case 'declaratieIndiener':
            return (
                <div className="grid gap-4 md:grid-cols-2">
                    <DeclaratiesCard declaraties={view.declaraties} />
                </div>
            );
    }
}
