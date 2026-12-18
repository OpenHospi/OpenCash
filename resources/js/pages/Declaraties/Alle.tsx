// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, router } from '@inertiajs/react';

import { type Boekjaren } from '@/components/boekjaar-select';
import { type DeclaratieStatus, StatusBadge } from '@/components/declaratie-status';
import { Page } from '@/components/page';
import { Empty, EmptyHeader, EmptyTitle } from '@/components/ui/empty';
import { Field, FieldLabel } from '@/components/ui/field';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useFormat, useMessages } from '@/lang';

interface Declaratie {
    id: number;
    href: string;
    date: string;
    person: string;
    description: string;
    cents: number;
    /** The IBAN in groups of four, or null once it was removed. */
    iban: string | null;
    status: DeclaratieStatus;
}

const ALLE = '/declaraties/alle';
const ALL = 'alle';
const STATUSES: DeclaratieStatus[] = ['ingediend', 'goedgekeurd', 'afgewezen', 'uitbetaald'];

/** Every declaratie of a boekjaar, filtered by status, for whoever reads them all. */
export default function Alle({
    boekjaren,
    status,
    declaraties,
}: {
    boekjaren: Boekjaren;
    status: DeclaratieStatus | null;
    declaraties: Declaratie[];
}) {
    const t = useMessages();
    const d = t.declaraties;
    const format = useFormat();
    const years = boekjaren.list.map(({ id, label }) => ({ value: String(id), label }));
    const statuses = [
        { value: ALL, label: d.allStatuses },
        ...STATUSES.map((value) => ({ value, label: d.status[value] })),
    ];
    const show = (boekjaar: string, chosen: string) =>
        router.get(ALLE, chosen === ALL ? { boekjaar } : { boekjaar, status: chosen });

    return (
        <Page title={t.navigation.alleDeclaraties} crumbs={[{ label: t.navigation.declaraties, href: '/declaraties' }]}>
            <div className="flex flex-wrap gap-4">
                <Field orientation="horizontal" className="w-auto">
                    <FieldLabel htmlFor="boekjaar" className="flex-none">
                        {t.common.boekjaar}
                    </FieldLabel>
                    <Select
                        items={years}
                        value={String(boekjaren.shown)}
                        onValueChange={(value: string | null) => value && show(value, status ?? ALL)}
                    >
                        <SelectTrigger id="boekjaar" className="w-36">
                            <SelectValue />
                        </SelectTrigger>
                        <SelectContent>
                            {years.map((item) => (
                                <SelectItem key={item.value} value={item.value}>
                                    {item.label}
                                </SelectItem>
                            ))}
                        </SelectContent>
                    </Select>
                </Field>
                <Field orientation="horizontal" className="w-auto">
                    <FieldLabel htmlFor="status" className="flex-none">
                        {t.common.status}
                    </FieldLabel>
                    <Select
                        items={statuses}
                        value={status ?? ALL}
                        onValueChange={(value: string | null) => value && show(String(boekjaren.shown), value)}
                    >
                        <SelectTrigger id="status" className="w-40">
                            <SelectValue />
                        </SelectTrigger>
                        <SelectContent>
                            {statuses.map((item) => (
                                <SelectItem key={item.value} value={item.value}>
                                    {item.label}
                                </SelectItem>
                            ))}
                        </SelectContent>
                    </Select>
                </Field>
            </div>
            {declaraties.length === 0 ? (
                <Empty className="border">
                    <EmptyHeader>
                        <EmptyTitle>{d.emptyYear}</EmptyTitle>
                    </EmptyHeader>
                </Empty>
            ) : (
                <div className="overflow-x-auto rounded-lg border">
                    <Table>
                        <TableCaption className="sr-only">{d.allCaption}</TableCaption>
                        <TableHeader className="bg-muted">
                            <TableRow>
                                <TableHead scope="col" className="hidden sm:table-cell">
                                    {t.common.date}
                                </TableHead>
                                <TableHead scope="col">{t.common.description}</TableHead>
                                <TableHead scope="col" className="hidden md:table-cell">
                                    {d.person}
                                </TableHead>
                                <TableHead scope="col" className="hidden lg:table-cell">
                                    {d.iban}
                                </TableHead>
                                <TableHead scope="col" className="text-right">
                                    {t.common.amount}
                                </TableHead>
                                <TableHead scope="col">{t.common.status}</TableHead>
                            </TableRow>
                        </TableHeader>
                        <TableBody>
                            {declaraties.map((declaratie) => (
                                <TableRow key={declaratie.id}>
                                    <TableCell className="hidden tabular-nums sm:table-cell">
                                        {format.date(declaratie.date)}
                                    </TableCell>
                                    <TableCell className="whitespace-normal">
                                        <Link
                                            href={declaratie.href}
                                            className="underline-offset-4 hover:underline"
                                            aria-label={d.open(declaratie.description)}
                                        >
                                            {declaratie.description}
                                        </Link>
                                        <div className="text-muted-foreground md:hidden">
                                            <span className="tabular-nums sm:hidden">
                                                {format.date(declaratie.date)} ·{' '}
                                            </span>
                                            {declaratie.person}
                                        </div>
                                        {declaratie.iban && (
                                            <div className="text-muted-foreground tabular-nums lg:hidden">
                                                {declaratie.iban}
                                            </div>
                                        )}
                                    </TableCell>
                                    <TableCell className="hidden md:table-cell">{declaratie.person}</TableCell>
                                    <TableCell className="hidden tabular-nums lg:table-cell">
                                        {declaratie.iban ?? '–'}
                                    </TableCell>
                                    <TableCell className="text-right tabular-nums">
                                        {format.money(declaratie.cents)}
                                    </TableCell>
                                    <TableCell>
                                        <StatusBadge status={declaratie.status} />
                                    </TableCell>
                                </TableRow>
                            ))}
                        </TableBody>
                    </Table>
                </div>
            )}
        </Page>
    );
}
