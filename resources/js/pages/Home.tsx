// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, router, usePage } from '@inertiajs/react';
import { CircleCheckIcon, CircleIcon, ChevronRightIcon, InfoIcon, NotebookPenIcon, PlusIcon } from 'lucide-react';
import { Fragment, type ReactNode } from 'react';

import { AccountLink, type AccountKind, KindBadge } from '@/components/account-link';
import type { Shell } from '@/components/app-sidebar';
import { useBoekjaar } from '@/components/boekjaar-menu';
import { BudgetWarningMark } from '@/components/budget-report';
import { type KvkExtractAsk, KvkExtractCard } from '@/components/kvk-extract-card';
import { type PontoConsent, PontoConsentBanner } from '@/components/ponto-consent-banner';
import { Page } from '@/components/page';
import { type TakeoverAsk, TakeoverNotice } from '@/components/takeover-notice';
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
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useFormat, useMessages } from '@/lang';
import type { Messages } from '@/lang/nl';

interface Ledger {
    canBook: boolean;
    figures: {
        money: number;
        result: number;
        receivable: number;
        lasten: number;
        /** The lasten booked against the begrote lasten of the latest version; null without a begroting. */
        /** With how many kostenplaatsen are near or over their budget; null without a begroting. */
        budget: { booked: number; total: number; percent: number; near: number; over: number } | null;
    };
    todo: { href: string; kind: keyof Messages['home']['todoKinds']; count: number }[];
    commissies: {
        id: number;
        number: string;
        name: string;
        href: string;
        baten: number;
        lasten: number;
        saldo: number;
    }[];
    entries: {
        id: number;
        number: string;
        date: string;
        description: string;
        kostenplaats: string | null;
        cents: number;
    }[];
}

/** The "Aan de slag" list of the penningmeester; the server ticks every item from its data. */
interface AanDeSlag {
    items: { item: keyof Messages['aanDeSlag']['items']; href: string; done: boolean; skipped: boolean }[];
    /** Only the penningmeester skips; the aspirant-penningmeester reads. */
    canSkip: boolean;
}

interface Kascommissie {
    /** The label of the boekjaar before, when there is one. */
    previous: string | null;
    contributie: {
        cents: number;
        href: string;
        /** What Congressus invoiced over the boekjaar, per member status; none without Congressus. */
        expected: { cents: number; statuses: { name: string | null; members: number; cents: number }[] } | null;
    } | null;
    rows: {
        id: number;
        number: string;
        name: string;
        kind: AccountKind;
        debit: number;
        credit: number;
        previous: number | null;
    }[];
}

/**
 * The overview the server prepared: the books for whoever reads them, the kascommissie's own
 * read-only view; a member without a role gets the own open declaraties.
 */
export default function Home({
    aanDeSlag,
    kvkUittreksel,
    overname,
    pontoConsent,
    ledger,
    kascommissie,
    declaraties,
}: {
    aanDeSlag: AanDeSlag | null;
    /** The ask for the KvK extract, while it can still speed up the review. */
    kvkUittreksel: KvkExtractAsk | null;
    /** An open takeover request the user may object to, as a role holder. */
    overname: TakeoverAsk | null;
    /** The bank's consent for Ponto when it ends soon or ended, for whoever may renew it. */
    pontoConsent: PontoConsent | null;
    ledger: Ledger | null;
    kascommissie: Kascommissie | null;
    /** A member without a role: how many own declaraties are open. */
    declaraties: { open: number; href: string } | null;
}) {
    const t = useMessages();
    const { shell } = usePage<{ shell: Shell }>().props;

    return (
        <Page title={t.navigation.overzicht}>
            <TakeoverNotice ask={overname} />
            <PontoConsentBanner consent={pontoConsent} />
            <KvkExtractCard ask={kvkUittreksel} />
            {aanDeSlag && <Start list={aanDeSlag} />}
            {ledger ? (
                <Books ledger={ledger} />
            ) : kascommissie ? (
                <Audit view={kascommissie} />
            ) : (
                <div className="grid gap-4 md:grid-cols-2">
                    <Card>
                        <CardHeader>
                            <CardTitle>{t.home.welcome(shell.user.name)}</CardTitle>
                        </CardHeader>
                    </Card>
                    {declaraties && (
                        <Card>
                            <CardHeader>
                                <CardDescription>{t.overview.myDeclaraties}</CardDescription>
                                <CardTitle className="text-2xl font-semibold tabular-nums">
                                    {t.overview.open(declaraties.open)}
                                </CardTitle>
                                <CardAction>
                                    <Link href={declaraties.href} className={buttonVariants({ size: 'sm' })}>
                                        <PlusIcon data-icon="inline-start" />
                                        {t.home.newDeclaratie}
                                    </Link>
                                </CardAction>
                            </CardHeader>
                        </Card>
                    )}
                </div>
            )}
        </Page>
    );
}

/** The work after the signup, each item linking to the screen that does it. */
function Start({ list }: { list: AanDeSlag }) {
    const a = useMessages().aanDeSlag;

    return (
        <Card>
            <CardHeader>
                <CardTitle>
                    <h2>{a.title}</h2>
                </CardTitle>
            </CardHeader>
            <CardContent>
                <ItemGroup>
                    {list.items.map(({ item, href, done, skipped }) => (
                        <Item key={item} size="sm" className="px-0">
                            {done ? (
                                <CircleCheckIcon className="size-5 shrink-0 text-primary" aria-label={a.done} />
                            ) : (
                                <CircleIcon className="size-5 shrink-0 text-muted-foreground" aria-hidden />
                            )}
                            <ItemContent className="flex-row items-center gap-1">
                                <ItemTitle className={done || skipped ? 'text-muted-foreground' : undefined}>
                                    <Link href={href} className="underline-offset-4 hover:underline">
                                        {a.items[item]}
                                    </Link>
                                </ItemTitle>
                                <Tooltip>
                                    <TooltipTrigger
                                        render={<Button variant="ghost" size="icon-xs" aria-label={a.hints[item]} />}
                                    >
                                        <InfoIcon />
                                    </TooltipTrigger>
                                    <TooltipContent className="max-w-64">{a.hints[item]}</TooltipContent>
                                </Tooltip>
                            </ItemContent>
                            <ItemActions>
                                {skipped && !done && <span className="text-sm text-muted-foreground">{a.skipped}</span>}
                                {list.canSkip && !done && !skipped && (
                                    <Button
                                        variant="ghost"
                                        size="sm"
                                        aria-label={a.skipItem(a.items[item])}
                                        onClick={() =>
                                            router.post('/aan-de-slag/overgeslagen', { item }, { preserveScroll: true })
                                        }
                                    >
                                        {a.skip}
                                    </Button>
                                )}
                            </ItemActions>
                        </Item>
                    ))}
                </ItemGroup>
            </CardContent>
        </Card>
    );
}

/** One key figure with a link to the report that makes it up. */
function Figure({
    label,
    value,
    href,
    children,
}: {
    label: string;
    value: string;
    href: string;
    children?: ReactNode;
}) {
    const t = useMessages();
    return (
        <Card className="@container/card">
            <CardHeader>
                <CardDescription>{label}</CardDescription>
                <CardAction>
                    <Link
                        href={href}
                        aria-label={t.home.openFigure(label)}
                        className={buttonVariants({ variant: 'ghost', size: 'icon-sm' })}
                    >
                        <ChevronRightIcon />
                    </Link>
                </CardAction>
                <CardTitle className="text-2xl font-semibold tabular-nums @[250px]/card:text-3xl">{value}</CardTitle>
                {children}
            </CardHeader>
        </Card>
    );
}

function Books({ ledger }: { ledger: Ledger }) {
    const boekjaar = useBoekjaar().id;
    const t = useMessages();
    const { date, money } = useFormat();
    const { figures, todo, commissies, entries } = ledger;

    if (entries.length === 0) {
        return (
            <Empty className="border border-dashed">
                <EmptyHeader>
                    <EmptyMedia variant="icon">
                        <NotebookPenIcon />
                    </EmptyMedia>
                    <EmptyTitle>{t.overview.emptyTitle}</EmptyTitle>
                    {ledger.canBook && <EmptyDescription>{t.overview.emptyLine}</EmptyDescription>}
                </EmptyHeader>
                {ledger.canBook && (
                    <EmptyContent>
                        <Link href="/boekingen/nieuw" className={buttonVariants()}>
                            <PlusIcon data-icon="inline-start" />
                            {t.boekingen.new}
                        </Link>
                    </EmptyContent>
                )}
            </Empty>
        );
    }

    return (
        <>
            <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
                <Figure
                    label={t.home.money}
                    value={money(figures.money)}
                    href={`/rapporten/grootboek?boekjaar=${boekjaar}`}
                />
                <Figure
                    label={t.home.result}
                    value={money(figures.result)}
                    href={`/rapporten/staat-van-baten-en-lasten?boekjaar=${boekjaar}`}
                />
                <Figure
                    label={t.home.receivable}
                    value={money(figures.receivable)}
                    href={`/rapporten/saldibalans?boekjaar=${boekjaar}&rekeningen=debiteuren`}
                />
                {figures.budget ? (
                    <Figure
                        label={t.home.budget}
                        value={money(figures.budget.booked)}
                        href={`/rapporten/kostenplaatsen?boekjaar=${boekjaar}`}
                    >
                        <p className="col-span-full text-sm text-muted-foreground tabular-nums">
                            {t.home.budgetOf(money(figures.budget.total))}
                        </p>
                        <Progress
                            value={Math.min(figures.budget.percent, 100)}
                            aria-label={t.begroting.used(figures.budget.percent)}
                            className="col-span-full mt-1 w-full"
                        />
                        {(['over', 'near'] as const).map(
                            (warning) =>
                                figures.budget &&
                                figures.budget[warning] > 0 && (
                                    <p
                                        key={warning}
                                        className="col-span-full flex items-center gap-1 text-sm text-muted-foreground"
                                    >
                                        <BudgetWarningMark warning={warning} text="none" />
                                        {t.home.budgetWarnings[warning](figures.budget[warning])}
                                    </p>
                                ),
                        )}
                    </Figure>
                ) : (
                    <Figure
                        label={t.figures.lasten}
                        value={money(figures.lasten)}
                        href={`/rapporten/kostenplaatsen?boekjaar=${boekjaar}`}
                    />
                )}
            </div>
            {commissies.length > 0 && (
                <section aria-labelledby="commissies" className="flex flex-col gap-3">
                    <h2 id="commissies" className="font-medium">
                        {t.home.commissies}
                    </h2>
                    <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
                        {commissies.map((commissie) => (
                            <Card key={commissie.id} className="@container/card">
                                <CardHeader>
                                    <CardDescription>
                                        <span className="tabular-nums">{commissie.number}</span> {commissie.name}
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
                            <Link
                                href={`/boekingen?boekjaar=${boekjaar}`}
                                className={buttonVariants({ variant: 'ghost', size: 'sm' })}
                            >
                                {t.home.allEntries}
                            </Link>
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
                                    <TableRow key={entry.id}>
                                        <TableCell className="tabular-nums">{date(entry.date)}</TableCell>
                                        <TableCell className="whitespace-normal">
                                            <Link
                                                href={`/boekingen/${entry.id}`}
                                                className="underline-offset-4 hover:underline"
                                            >
                                                {entry.description}
                                            </Link>
                                        </TableCell>
                                        <TableCell className="hidden md:table-cell">{entry.kostenplaats}</TableCell>
                                        <TableCell className="text-right tabular-nums">{money(entry.cents)}</TableCell>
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

/** The kascommissie's view: the contributie and the saldibalans beside the boekjaar before, without any action. */
function Audit({ view }: { view: Kascommissie }) {
    const t = useMessages();
    const { money } = useFormat();
    const chosen = useBoekjaar();
    const year = chosen.label;
    const amount = (cents: number) => (cents ? money(cents) : '');

    if (view.rows.length === 0) {
        return (
            <Empty className="border border-dashed">
                <EmptyHeader>
                    <EmptyMedia variant="icon">
                        <NotebookPenIcon />
                    </EmptyMedia>
                    <EmptyTitle>{t.overview.emptyTitle}</EmptyTitle>
                </EmptyHeader>
            </Empty>
        );
    }

    return (
        <>
            {view.contributie && (
                <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
                    <Figure
                        label={t.home.contributie}
                        value={money(view.contributie.cents)}
                        href={view.contributie.href}
                    >
                        {view.contributie.expected && (
                            <dl className="text-muted-foreground col-span-full grid grid-cols-[1fr_auto] gap-x-4 text-sm tabular-nums">
                                {view.contributie.expected.statuses.map((status) => (
                                    <Fragment key={status.name ?? ''}>
                                        <dt>{t.home.contributieLine(status.members, status.name)}</dt>
                                        <dd className="text-right">{money(status.cents)}</dd>
                                    </Fragment>
                                ))}
                                <dt className="text-foreground font-medium">{t.home.expected}</dt>
                                <dd className="text-foreground text-right font-medium">
                                    {money(view.contributie.expected.cents)}
                                </dd>
                            </dl>
                        )}
                    </Figure>
                </div>
            )}
            <Card>
                <CardHeader>
                    <CardTitle id="saldibalans">
                        <h2>{t.navigation.saldibalans}</h2>
                    </CardTitle>
                    <CardAction>
                        <Link
                            href={`/boekingen?boekjaar=${chosen.id}`}
                            className={buttonVariants({ variant: 'ghost', size: 'sm' })}
                        >
                            {t.home.allEntries}
                        </Link>
                    </CardAction>
                </CardHeader>
                <CardContent>
                    <Table aria-labelledby="saldibalans">
                        <TableCaption className="sr-only">
                            {t.rapporten.caption(t.navigation.saldibalans, year)}
                        </TableCaption>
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
                                {view.previous && (
                                    <TableHead scope="col" className="hidden text-right md:table-cell">
                                        {view.previous}
                                    </TableHead>
                                )}
                            </TableRow>
                        </TableHeader>
                        <TableBody>
                            {view.rows.map((row) => (
                                <TableRow key={row.id}>
                                    <TableHead
                                        scope="row"
                                        className="font-normal whitespace-normal hyphens-auto max-sm:wrap-anywhere"
                                    >
                                        <AccountLink
                                            number={row.number}
                                            name={row.name}
                                            href={`/rapporten/grootboek/${row.id}?boekjaar=${chosen.id}`}
                                        />
                                    </TableHead>
                                    <TableCell className="hidden sm:table-cell">
                                        <KindBadge kind={row.kind} />
                                    </TableCell>
                                    <TableCell className="text-right tabular-nums">{amount(row.debit)}</TableCell>
                                    <TableCell className="text-right tabular-nums">{amount(row.credit)}</TableCell>
                                    {row.previous !== null && (
                                        <TableCell className="hidden text-right text-muted-foreground tabular-nums md:table-cell">
                                            {money(row.previous)}
                                        </TableCell>
                                    )}
                                </TableRow>
                            ))}
                        </TableBody>
                    </Table>
                </CardContent>
            </Card>
        </>
    );
}
