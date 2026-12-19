// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, router } from '@inertiajs/react';
import { NotebookPenIcon, PlusIcon, SearchIcon, Undo2Icon } from 'lucide-react';

import { Page } from '@/components/page';
import { Badge } from '@/components/ui/badge';
import { buttonVariants } from '@/components/ui/button';
import { Empty, EmptyContent, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle } from '@/components/ui/empty';
import { Field, FieldLabel } from '@/components/ui/field';
import { InputGroup, InputGroupAddon, InputGroupInput } from '@/components/ui/input-group';
import {
    Pagination,
    PaginationContent,
    PaginationItem,
    PaginationLink,
    PaginationNext,
    PaginationPrevious,
} from '@/components/ui/pagination';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useFormat, useMessages } from '@/lang';
import { Form } from '@/lib/form';

interface Entry {
    id: number;
    /** The number in its boekjaar, as "2026-0042". */
    number: string;
    date: string;
    description: string;
    /** The first kostenplaats of its lines, as "210 Borrel". */
    kostenplaats: string | null;
    /** The total of the debit lines, in cents. */
    cents: number;
    /** A reversal or a corrected entry. */
    correction: boolean;
}

interface Props {
    canBook: boolean;
    /** The shown boekjaar is the first one, which holds the beginbalans. */
    beginbalans: boolean;
    boekjaren: { id: number; label: string }[];
    boekjaar: number;
    entries: Entry[];
    /** What the list searched the descriptions and numbers of the boekjaar for. */
    search: string | null;
    page: { current: number; last: number; total: number };
}

const BOEKINGEN = '/boekingen';

/** The entries of a boekjaar, the newest first, after shadcn/ui's data table. */
export default function Index({ canBook, beginbalans, boekjaren, boekjaar, entries, search, page }: Props) {
    const t = useMessages();
    const format = useFormat();
    const year = boekjaren.find((item) => item.id === boekjaar)?.label ?? '';
    const href = (number: number) =>
        `${BOEKINGEN}?${new URLSearchParams({ boekjaar: String(boekjaar), ...(search ? { zoek: search } : {}), page: String(number) })}`;
    const items = boekjaren.map((item) => ({ value: String(item.id), label: item.label }));
    const newEntry = (
        <Link href={`${BOEKINGEN}/nieuw`} className={buttonVariants()}>
            <PlusIcon data-icon="inline-start" />
            {t.boekingen.new}
        </Link>
    );

    return (
        <Page
            title={t.navigation.boekingen}
            action={
                (beginbalans || canBook) && (
                    <div className="flex flex-wrap gap-2">
                        {beginbalans && (
                            <Link href="/beginbalans" className={buttonVariants({ variant: 'outline' })}>
                                {t.navigation.beginbalans}
                            </Link>
                        )}
                        {canBook && newEntry}
                    </div>
                )
            }
            filters={
                <>
                    <Field orientation="horizontal" className="w-auto">
                        <FieldLabel htmlFor="boekjaar" className="flex-none">
                            {t.common.boekjaar}
                        </FieldLabel>
                        <Select
                            items={items}
                            value={String(boekjaar)}
                            onValueChange={(value: string | null) =>
                                value && router.get(BOEKINGEN, { boekjaar: value })
                            }
                        >
                            <SelectTrigger id="boekjaar" className="w-36">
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
                    <Form action={BOEKINGEN} method="get" role="search" className="w-full sm:w-72">
                        <input type="hidden" name="boekjaar" value={boekjaar} />
                        <InputGroup>
                            <InputGroupAddon>
                                <SearchIcon />
                            </InputGroupAddon>
                            <InputGroupInput
                                type="search"
                                name="zoek"
                                defaultValue={search ?? ''}
                                aria-label={t.boekingen.searchIn(year)}
                                placeholder={t.boekingen.search}
                            />
                        </InputGroup>
                    </Form>
                </>
            }
        >
            {entries.length === 0 && search ? (
                <p className="text-muted-foreground">{t.boekingen.noMatch(search)}</p>
            ) : entries.length === 0 ? (
                <Empty className="border border-dashed">
                    <EmptyHeader>
                        <EmptyMedia variant="icon">
                            <NotebookPenIcon />
                        </EmptyMedia>
                        <EmptyTitle>{t.boekingen.emptyTitle}</EmptyTitle>
                        <EmptyDescription>{t.boekingen.emptyLine}</EmptyDescription>
                    </EmptyHeader>
                    {canBook && <EmptyContent>{newEntry}</EmptyContent>}
                </Empty>
            ) : (
                <div className="flex flex-col gap-4">
                    <div className="overflow-hidden rounded-lg border">
                        <Table>
                            <TableCaption className="sr-only">{t.boekingen.caption(year)}</TableCaption>
                            <TableHeader className="bg-muted">
                                <TableRow>
                                    <TableHead scope="col" className="hidden sm:table-cell">
                                        {t.boekingen.number}
                                    </TableHead>
                                    <TableHead scope="col" className="hidden sm:table-cell">
                                        {t.common.date}
                                    </TableHead>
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
                                        <TableCell className="hidden font-medium tabular-nums sm:table-cell">
                                            <Link
                                                href={`${BOEKINGEN}/${entry.id}`}
                                                className="underline-offset-4 hover:underline"
                                                aria-label={t.rekening.openEntry(entry.number)}
                                            >
                                                {entry.number}
                                            </Link>
                                        </TableCell>
                                        <TableCell className="hidden tabular-nums sm:table-cell">
                                            {format.date(entry.date)}
                                        </TableCell>
                                        <TableCell className="whitespace-normal sm:max-w-64">
                                            <div className="text-muted-foreground tabular-nums sm:hidden">
                                                <Link
                                                    href={`${BOEKINGEN}/${entry.id}`}
                                                    className="font-medium text-foreground underline-offset-4 hover:underline"
                                                    aria-label={t.rekening.openEntry(entry.number)}
                                                >
                                                    {entry.number}
                                                </Link>{' '}
                                                · {format.date(entry.date)}
                                            </div>
                                            <div className="flex flex-wrap items-center gap-2">
                                                {entry.description}
                                                {entry.correction && (
                                                    <Badge variant="secondary">
                                                        <Undo2Icon />
                                                        {t.boekingen.correction}
                                                    </Badge>
                                                )}
                                            </div>
                                        </TableCell>
                                        <TableCell className="hidden md:table-cell">
                                            {entry.kostenplaats ?? ''}
                                        </TableCell>
                                        <TableCell className="text-right tabular-nums">
                                            {format.money(entry.cents)}
                                        </TableCell>
                                    </TableRow>
                                ))}
                            </TableBody>
                        </Table>
                    </div>
                    <div className="flex flex-col items-center gap-2 sm:flex-row sm:justify-between">
                        <p className="text-sm text-muted-foreground">{t.boekingen.count(page.total)}</p>
                        {page.last > 1 && (
                            <Pagination className="mx-0 w-auto">
                                <PaginationContent>
                                    {page.current > 1 && (
                                        <PaginationItem>
                                            <PaginationPrevious href={href(page.current - 1)} />
                                        </PaginationItem>
                                    )}
                                    {Array.from({ length: page.last }, (_, i) => i + 1).map((number) => (
                                        <PaginationItem key={number}>
                                            <PaginationLink href={href(number)} isActive={number === page.current}>
                                                {number}
                                            </PaginationLink>
                                        </PaginationItem>
                                    ))}
                                    {page.current < page.last && (
                                        <PaginationItem>
                                            <PaginationNext href={href(page.current + 1)} />
                                        </PaginationItem>
                                    )}
                                </PaginationContent>
                            </Pagination>
                        )}
                    </div>
                </div>
            )}
        </Page>
    );
}
