// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link } from '@inertiajs/react';
import { CalendarClockIcon, ChevronRightIcon, DownloadIcon, PlusIcon } from 'lucide-react';

import { Page } from '@/components/page';
import { RowActions } from '@/components/row-actions';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import {
    AlertDialog,
    AlertDialogAction,
    AlertDialogCancel,
    AlertDialogContent,
    AlertDialogDescription,
    AlertDialogFooter,
    AlertDialogHeader,
    AlertDialogTitle,
    AlertDialogTrigger,
} from '@/components/ui/alert-dialog';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox } from '@/components/ui/checkbox';
import { Field, FieldLabel } from '@/components/ui/field';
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
import { Textarea } from '@/components/ui/textarea';
import { Item, ItemActions, ItemContent, ItemDescription, ItemGroup, ItemTitle } from '@/components/ui/item';
import { useFormat, useMessages } from '@/lang';
import type { Messages } from '@/lang/nl';

interface Check {
    key: keyof Messages['jaarstukken']['checks'];
    done: boolean;
    count?: number;
    href: string | null;
}
/** The one depreciation entry the server proposes for every fixed asset. */
interface Depreciation {
    date: string;
    total: number;
    debit: string;
    credit: string;
    entry: string | null;
    lines: { asset: string; kostenplaats: string; cents: number }[];
}

/** The proposed resultaatbestemming; `cents` is signed by its effect on the result. */
interface Bestemming {
    year: string;
    result: number;
    rows: { kind: 'toevoeging' | 'onttrekking'; reserve: string; cents: number; why: string }[];
    rest: number;
    restTo: string;
    entry: string | null;
}

/** One reserve's movement over the boekjaar. */
interface Movement {
    name: string;
    year: string;
    begin: number;
    added: number;
    withdrawn: number;
    /** The herbestemming into this reserve, negative out of it; outside the result. */
    moved: number;
    end: number;
}

interface Accrual {
    kind: 'ontvangen' | 'betalen';
    description: string;
    account: string;
    cents: number;
    entry: string | null;
}

/** Walks the year end as one piece of work: the checklist people tick, the accruals, and the jaarstukken to print and sign. */
export default function Jaarafsluiting({
    canBook,
    boekjaar,
    checks,
    depreciation,
    bestemming,
    equity,
    accruals,
}: {
    canBook: boolean;
    boekjaar: { year: string; end: string; deadline: string };
    checks: Check[];
    depreciation: Depreciation;
    bestemming: Bestemming;
    equity: { rows: Movement[]; total: Omit<Movement, 'name'> };
    accruals: Accrual[];
}) {
    const t = useMessages();
    const j = t.jaarafsluiting;
    const s = t.jaarstukken;
    const { date, money } = useFormat();
    const documents = [
        { name: s.balans, optional: false },
        { name: s.resultaat, optional: false },
        { name: s.bestuursverslag, optional: false },
        { name: s.equity, optional: false },
        { name: s.kascommissie, optional: true },
    ];

    return (
        <Page
            title={j.title(boekjaar.year)}
            action={canBook && <CloseYear year={boekjaar.year} open={checks.filter((check) => !check.done).length} />}
        >
            <Alert>
                <CalendarClockIcon />
                <AlertTitle>{s.deadline(date(boekjaar.deadline))}</AlertTitle>
                <AlertDescription>{s.deadlineWhy}</AlertDescription>
            </Alert>
            <div className="grid grid-cols-1 items-start gap-6 xl:grid-cols-2">
                <Card>
                    <CardHeader>
                        <CardTitle>{s.checklist}</CardTitle>
                    </CardHeader>
                    <CardContent className="flex flex-col gap-3">
                        {checks.map((check) => (
                            <div key={check.key} className="flex items-center gap-3">
                                <Field orientation="horizontal" className="flex-1">
                                    <Checkbox
                                        id={`check-${check.key}`}
                                        defaultChecked={check.done}
                                        disabled={!canBook}
                                    />
                                    <FieldLabel htmlFor={`check-${check.key}`} className="font-normal">
                                        {s.checks[check.key]}
                                    </FieldLabel>
                                </Field>
                                {check.count !== undefined && <Badge variant="outline">{j.open(check.count)}</Badge>}
                                {check.href && (
                                    <Button
                                        variant="ghost"
                                        size="icon"
                                        nativeButton={false}
                                        render={
                                            <Link href={check.href} aria-label={`${j.go}: ${s.checks[check.key]}`} />
                                        }
                                    >
                                        <ChevronRightIcon />
                                    </Button>
                                )}
                            </div>
                        ))}
                        <Button
                            variant="link"
                            className="self-start px-0"
                            nativeButton={false}
                            render={<Link href="/_fixtures/beginbalans" />}
                        >
                            {t.navigation.beginbalans}
                        </Button>
                    </CardContent>
                </Card>
                <Card>
                    <CardHeader>
                        <CardTitle>{j.accruals}</CardTitle>
                    </CardHeader>
                    <CardContent className="flex flex-col gap-4">
                        <ItemGroup className="gap-2">
                            {accruals.map((accrual) => (
                                <Item key={accrual.description} variant="outline" size="sm">
                                    <ItemContent>
                                        <ItemTitle>
                                            {accrual.description}
                                            <Badge variant="secondary">
                                                {accrual.kind === 'ontvangen' ? j.ontvangen : j.betalen}
                                            </Badge>
                                        </ItemTitle>
                                        <ItemDescription>
                                            {accrual.account} · {accrual.entry ? j.booked(accrual.entry) : j.notBooked}
                                        </ItemDescription>
                                    </ItemContent>
                                    <ItemActions className="tabular-nums">{money(accrual.cents)}</ItemActions>
                                </Item>
                            ))}
                        </ItemGroup>
                        {canBook && (
                            <div className="flex flex-wrap gap-2">
                                <Button
                                    variant="outline"
                                    size="sm"
                                    nativeButton={false}
                                    render={<Link href="/_fixtures/boekingen/nieuw?soort=memoriaal" />}
                                >
                                    <PlusIcon data-icon="inline-start" />
                                    {j.addOntvangen}
                                </Button>
                                <Button
                                    variant="outline"
                                    size="sm"
                                    nativeButton={false}
                                    render={<Link href="/_fixtures/boekingen/nieuw?soort=memoriaal" />}
                                >
                                    <PlusIcon data-icon="inline-start" />
                                    {j.addBetalen}
                                </Button>
                            </div>
                        )}
                    </CardContent>
                </Card>
                <DepreciationStep canBook={canBook} depreciation={depreciation} />
                <BestemmingStep canBook={canBook} bestemming={bestemming} />
                <Card className="xl:col-span-2">
                    <CardHeader>
                        <CardTitle>{t.navigation.jaarstukken}</CardTitle>
                        <CardDescription>{s.sign}</CardDescription>
                    </CardHeader>
                    <CardContent>
                        <ItemGroup className="gap-2">
                            {documents.map((document) => (
                                <Item key={document.name} variant="outline" size="sm">
                                    <ItemContent>
                                        <ItemTitle>
                                            {document.name}
                                            {document.optional && <Badge variant="outline">{s.optional}</Badge>}
                                        </ItemTitle>
                                    </ItemContent>
                                    <ItemActions>
                                        <RowActions
                                            name={document.name}
                                            actions={[
                                                { label: s.download, icon: DownloadIcon, onSelect: () => undefined },
                                            ]}
                                        />
                                    </ItemActions>
                                </Item>
                            ))}
                        </ItemGroup>
                        <EquityTable equity={equity} />
                    </CardContent>
                </Card>
            </div>
        </Page>
    );
}

/** Closes the boekjaar; open checklist points warn and ask for a reason, they never block. */
function CloseYear({ year, open }: { year: string; open: number }) {
    const j = useMessages().jaarafsluiting;
    const common = useMessages().common;

    return (
        <AlertDialog>
            <AlertDialogTrigger render={<Button variant="outline" />}>{j.close}</AlertDialogTrigger>
            <AlertDialogContent>
                <form onSubmit={(event) => event.preventDefault()} className="grid gap-4">
                    <AlertDialogHeader>
                        <AlertDialogTitle>{j.closeTitle(year)}</AlertDialogTitle>
                        <AlertDialogDescription>{j.closeLine}</AlertDialogDescription>
                    </AlertDialogHeader>
                    {open > 0 && (
                        <Field>
                            <FieldLabel htmlFor="close-reason">{j.closeReason(open)}</FieldLabel>
                            <Textarea id="close-reason" required />
                        </Field>
                    )}
                    <AlertDialogFooter>
                        <AlertDialogCancel>{common.cancel}</AlertDialogCancel>
                        <AlertDialogAction type="submit">{j.close}</AlertDialogAction>
                    </AlertDialogFooter>
                </form>
            </AlertDialogContent>
        </AlertDialog>
    );
}

/** Shows the one depreciation entry the server proposes for every asset, which the penningmeester confirms. */
function DepreciationStep({ canBook, depreciation }: { canBook: boolean; depreciation: Depreciation }) {
    const t = useMessages();
    const j = t.jaarafsluiting;
    const { date, money } = useFormat();

    return (
        <Card>
            <CardHeader>
                <CardTitle>{j.depreciation}</CardTitle>
                <CardDescription>
                    {j.depreciationLine(date(depreciation.date), depreciation.debit, depreciation.credit)}
                </CardDescription>
            </CardHeader>
            <CardContent className="flex flex-col gap-4">
                <div className="overflow-x-auto rounded-lg border">
                    <Table>
                        <TableCaption className="sr-only">{j.depreciation}</TableCaption>
                        <TableHeader className="bg-muted">
                            <TableRow>
                                <TableHead scope="col">{j.asset}</TableHead>
                                <TableHead scope="col" className="hidden sm:table-cell">
                                    {t.common.kostenplaats}
                                </TableHead>
                                <TableHead scope="col" className="text-right">
                                    {j.amount}
                                </TableHead>
                            </TableRow>
                        </TableHeader>
                        <TableBody>
                            {depreciation.lines.map((line) => (
                                <TableRow key={line.asset}>
                                    <TableHead scope="row" className="font-normal">
                                        {line.asset}
                                    </TableHead>
                                    <TableCell className="hidden sm:table-cell">{line.kostenplaats}</TableCell>
                                    <TableCell className="text-right tabular-nums">{money(line.cents)}</TableCell>
                                </TableRow>
                            ))}
                        </TableBody>
                        <TableFooter>
                            <TableRow>
                                <TableHead scope="row">{t.common.total}</TableHead>
                                <TableCell className="hidden sm:table-cell" />
                                <TableCell className="text-right tabular-nums">{money(depreciation.total)}</TableCell>
                            </TableRow>
                        </TableFooter>
                    </Table>
                </div>
                {depreciation.entry ? (
                    <p className="text-sm">{j.booked(depreciation.entry)}</p>
                ) : (
                    canBook && (
                        <form onSubmit={(event) => event.preventDefault()}>
                            <Button type="submit">{j.depreciationSubmit}</Button>
                        </form>
                    )
                )}
            </CardContent>
        </Card>
    );
}

/** Shows the result of the year, the reserve movements the ALV decided and the rest to the algemene reserve, confirmed at once. */
function BestemmingStep({ canBook, bestemming }: { canBook: boolean; bestemming: Bestemming }) {
    const t = useMessages();
    const j = t.jaarafsluiting;
    const { money, signed } = useFormat();

    return (
        <Card>
            <CardHeader>
                <CardTitle>{j.bestemming}</CardTitle>
            </CardHeader>
            <CardContent className="flex flex-col gap-4">
                <div className="overflow-x-auto rounded-lg border">
                    <Table>
                        <TableCaption className="sr-only">{j.bestemming}</TableCaption>
                        <TableHeader className="bg-muted">
                            <TableRow>
                                <TableHead scope="col">{t.common.description}</TableHead>
                                <TableHead scope="col" className="text-right">
                                    {j.amount}
                                </TableHead>
                            </TableRow>
                        </TableHeader>
                        <TableBody>
                            <TableRow>
                                <TableHead scope="row">{j.result(bestemming.year)}</TableHead>
                                <TableCell className="text-right tabular-nums">{money(bestemming.result)}</TableCell>
                            </TableRow>
                            {bestemming.rows.map((row) => (
                                <TableRow key={`${row.kind}-${row.reserve}`}>
                                    <TableHead scope="row" className="font-normal whitespace-normal">
                                        {j.kinds[row.kind](row.reserve)}
                                        <div className="text-xs text-muted-foreground">{row.why}</div>
                                    </TableHead>
                                    <TableCell className="text-right tabular-nums">{signed(row.cents)}</TableCell>
                                </TableRow>
                            ))}
                        </TableBody>
                        <TableFooter>
                            <TableRow>
                                <TableHead scope="row">{j.rest(bestemming.restTo)}</TableHead>
                                <TableCell className="text-right tabular-nums">{signed(bestemming.rest)}</TableCell>
                            </TableRow>
                        </TableFooter>
                    </Table>
                </div>
                {bestemming.entry ? (
                    <p className="text-sm">{j.booked(bestemming.entry)}</p>
                ) : (
                    canBook && (
                        <form onSubmit={(event) => event.preventDefault()}>
                            <Button type="submit">{j.bestemmingSubmit}</Button>
                        </form>
                    )
                )}
            </CardContent>
        </Card>
    );
}

/** Shows the movement of every reserve over the boekjaar, as the jaarstukken print it. */
function EquityTable({ equity }: { equity: { rows: Movement[]; total: Omit<Movement, 'name'> } }) {
    const t = useMessages();
    const r = t.reserves;
    const { money, signed } = useFormat();
    const cells = (row: Omit<Movement, 'name'>) => (
        <>
            <TableCell className="hidden text-right tabular-nums sm:table-cell">{money(row.begin)}</TableCell>
            <TableCell className="hidden text-right tabular-nums md:table-cell">{money(row.added)}</TableCell>
            <TableCell className="hidden text-right tabular-nums md:table-cell">{money(row.withdrawn)}</TableCell>
            <TableCell className="hidden text-right tabular-nums md:table-cell">{signed(row.moved)}</TableCell>
            <TableCell className="text-right tabular-nums">{money(row.end)}</TableCell>
        </>
    );

    return (
        <section aria-labelledby="equity-title" className="mt-6 flex flex-col gap-2">
            <h2 id="equity-title" className="font-medium">
                {t.jaarstukken.equity}
            </h2>
            <div className="overflow-x-auto rounded-lg border">
                <Table>
                    <TableCaption className="sr-only">{t.jaarstukken.equity}</TableCaption>
                    <TableHeader className="bg-muted">
                        <TableRow>
                            <TableHead scope="col">{t.common.name}</TableHead>
                            <TableHead scope="col" className="hidden text-right sm:table-cell">
                                {r.begin}
                            </TableHead>
                            <TableHead scope="col" className="hidden text-right md:table-cell">
                                {r.added}
                            </TableHead>
                            <TableHead scope="col" className="hidden text-right md:table-cell">
                                {r.withdrawn}
                            </TableHead>
                            <TableHead scope="col" className="hidden text-right md:table-cell">
                                {r.moved}
                            </TableHead>
                            <TableHead scope="col" className="text-right">
                                {r.end}
                            </TableHead>
                        </TableRow>
                    </TableHeader>
                    <TableBody>
                        {equity.rows.map((row) => (
                            <TableRow key={row.name}>
                                <TableHead scope="row" className="font-normal whitespace-normal">
                                    {row.name}
                                </TableHead>
                                {cells(row)}
                            </TableRow>
                        ))}
                    </TableBody>
                    <TableFooter>
                        <TableRow>
                            <TableHead scope="row">{t.common.total}</TableHead>
                            {cells(equity.total)}
                        </TableRow>
                    </TableFooter>
                </Table>
            </div>
        </section>
    );
}
