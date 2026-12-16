// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { Link, router } from '@inertiajs/react';

import { KindBadge, type AccountKind } from '@/components/account-link';
import { BoekjaarSelect } from '@/components/boekjaar-select';
import type { Numbered } from '@/components/numbered-select';
import { Page } from '@/components/page';
import { Field, FieldLabel } from '@/components/ui/field';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Switch } from '@/components/ui/switch';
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

interface Line {
    date: string;
    entry: string;
    description: string;
    kostenplaats: string | null;
    in: number;
    out: number;
    saldo: number;
    corrected: boolean;
    counter: string;
}

interface Props {
    account: { number: string; name: string; kind: AccountKind };
    boekjaren: string[];
    begin: { date: string; saldo: number };
    end: { date: string; saldo: number };
    lines: Line[];
    hideCorrected: boolean;
    kostenplaatsen: Numbered[];
}

/** Shows one account in the boekjaar: beginsaldo, every line with the running saldo the server computed, and eindsaldo. */
export default function Rekening({ account, boekjaren, begin, end, lines, hideCorrected, kostenplaatsen }: Props) {
    const t = useMessages();
    const r = t.rekening;
    const { date, money } = useFormat();
    const year = boekjaren[0] ?? '';
    const periods = (Object.keys(r.periods) as (keyof typeof r.periods)[]).map((value) => ({
        value,
        label: r.periods[value],
    }));
    const kostenplaatsItems = [
        { value: 'all', label: r.allKostenplaatsen },
        ...kostenplaatsen.map(({ value, number, name }) => ({ value, label: `${number} ${name}` })),
    ];
    const filter = (label: string, id: string, items: { value: string; label: string }[]) => (
        <Field className="w-auto">
            <FieldLabel htmlFor={id} className="sr-only">
                {label}
            </FieldLabel>
            <Select defaultValue={items[0]?.value} items={items}>
                <SelectTrigger id={id} className="w-full sm:w-44">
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

    return (
        <Page
            title={`${account.number} ${account.name}`}
            crumbs={[{ label: t.navigation.grootboek, href: '/_fixtures/rapporten/grootboek' }]}
            line={<KindBadge kind={account.kind} />}
            filters={<BoekjaarSelect boekjaren={boekjaren} />}
        >
            <div className="flex flex-col gap-3 sm:flex-row sm:flex-wrap sm:items-center">
                {filter(r.period, 'period', periods)}
                {filter(t.common.kostenplaats, 'kostenplaats', kostenplaatsItems)}
                <Field orientation="horizontal" className="w-auto sm:ml-auto">
                    <Switch
                        id="hide-corrected"
                        checked={hideCorrected}
                        onCheckedChange={(checked) =>
                            router.get(
                                '/_fixtures/rekening',
                                { nummer: account.number, ...(checked ? { verberg: 1 } : {}) },
                                { preserveScroll: true },
                            )
                        }
                    />
                    <FieldLabel htmlFor="hide-corrected" className="font-normal">
                        {r.showCorrected}
                    </FieldLabel>
                </Field>
            </div>
            <div className="overflow-x-auto rounded-lg border">
                <Table>
                    <TableCaption className="sr-only">
                        {r.caption(`${account.number} ${account.name}`, year)}
                    </TableCaption>
                    <TableHeader className="bg-muted">
                        <TableRow>
                            <TableHead scope="col" className="hidden sm:table-cell">
                                {t.common.date}
                            </TableHead>
                            <TableHead scope="col" className="hidden sm:table-cell">
                                {r.entry}
                            </TableHead>
                            <TableHead scope="col">{t.common.description}</TableHead>
                            <TableHead scope="col" className="hidden lg:table-cell">
                                {t.common.kostenplaats}
                            </TableHead>
                            <TableHead scope="col" className="text-right max-sm:px-1">
                                {t.rapporten.debit}
                            </TableHead>
                            <TableHead scope="col" className="text-right max-sm:px-1">
                                {t.rapporten.credit}
                            </TableHead>
                            <TableHead scope="col" className="text-right max-sm:px-1">
                                {r.saldo}
                            </TableHead>
                        </TableRow>
                    </TableHeader>
                    <TableBody>
                        <TableRow className="bg-muted/50">
                            <TableCell className="hidden tabular-nums sm:table-cell">{date(begin.date)}</TableCell>
                            <TableCell className="hidden sm:table-cell" />
                            <TableHead scope="row">{r.begin}</TableHead>
                            <TableCell className="hidden lg:table-cell" />
                            <TableCell />
                            <TableCell />
                            <TableCell className="text-right font-medium tabular-nums max-sm:px-1">
                                {money(begin.saldo)}
                            </TableCell>
                        </TableRow>
                        {lines.map((line) => (
                            <TableRow
                                key={`${line.entry}-${line.date}`}
                                className={line.corrected ? 'text-muted-foreground' : undefined}
                            >
                                <TableCell className="hidden tabular-nums sm:table-cell">{date(line.date)}</TableCell>
                                <TableCell className="hidden tabular-nums sm:table-cell">
                                    <Link
                                        href={`/_fixtures/boekingen/${line.entry}`}
                                        className="underline-offset-4 hover:underline"
                                        aria-label={r.openEntry(line.entry)}
                                    >
                                        {line.entry}
                                    </Link>
                                </TableCell>
                                <TableCell className="whitespace-normal hyphens-auto max-sm:wrap-anywhere sm:max-w-64">
                                    <div className="text-muted-foreground tabular-nums sm:hidden">
                                        <Link
                                            href={`/_fixtures/boekingen/${line.entry}`}
                                            className="font-medium text-foreground underline-offset-4 hover:underline"
                                            aria-label={r.openEntry(line.entry)}
                                        >
                                            {line.entry}
                                        </Link>{' '}
                                        · {date(line.date)}
                                    </div>
                                    {line.description}
                                    <div className="text-xs text-muted-foreground">{line.counter}</div>
                                </TableCell>
                                <TableCell className="hidden lg:table-cell">{line.kostenplaats ?? ''}</TableCell>
                                <TableCell className="text-right tabular-nums max-sm:px-1">
                                    {line.in ? money(line.in) : ''}
                                </TableCell>
                                <TableCell className="text-right tabular-nums max-sm:px-1">
                                    {line.out ? money(line.out) : ''}
                                </TableCell>
                                <TableCell className="text-right tabular-nums max-sm:px-1">
                                    {money(line.saldo)}
                                </TableCell>
                            </TableRow>
                        ))}
                    </TableBody>
                    <TableFooter>
                        <TableRow>
                            <TableCell className="hidden tabular-nums sm:table-cell">{date(end.date)}</TableCell>
                            <TableCell className="hidden sm:table-cell" />
                            <TableHead scope="row">{r.end}</TableHead>
                            <TableCell className="hidden lg:table-cell" />
                            <TableCell />
                            <TableCell />
                            <TableCell className="text-right tabular-nums max-sm:px-1">{money(end.saldo)}</TableCell>
                        </TableRow>
                    </TableFooter>
                </Table>
            </div>
        </Page>
    );
}
