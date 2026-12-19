// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, router } from '@inertiajs/react';
import { CopyIcon, MoreHorizontalIcon, NotebookPenIcon, PlusIcon, SearchIcon, Undo2Icon } from 'lucide-react';

import { BoekjaarSelect } from '@/components/boekjaar-select';
import { Page } from '@/components/page';
import { rowActionsCell } from '@/components/row-actions';
import { Badge } from '@/components/ui/badge';
import { Button, buttonVariants } from '@/components/ui/button';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuItem,
    DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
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
import { Switch } from '@/components/ui/switch';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useFormat, useMessages } from '@/lang';
import { Form } from '@/lib/form';

interface Entry {
    number: string;
    date: string;
    description: string;
    kostenplaats: string | null;
    cents: number;
    corrects?: string;
    correctedBy?: string;
    reverses?: string;
}

interface Props {
    canBook: boolean;
    boekjaren: string[];
    search: string;
    hideCorrected: boolean;
    entries: Entry[];
    page: { current: number; last: number; total: number };
}

// The journal entries of a boekjaar after shadcn/ui's data table: search and boekjaar over the
// table, a menu per row, the server's pages under it.
export default function Boekingen({ canBook, boekjaren, search, hideCorrected, entries, page }: Props) {
    const t = useMessages();
    const format = useFormat();
    const [year = ''] = boekjaren;
    const newEntry = (
        <Link href="/_fixtures/boekingen/nieuw" className={buttonVariants()}>
            <PlusIcon data-icon="inline-start" />
            {t.boekingen.new}
        </Link>
    );

    return (
        <Page title={t.navigation.boekingen} action={canBook && newEntry}>
            {entries.length === 0 ? (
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
                    <div className="flex flex-col gap-3 md:flex-row md:items-center">
                        <Form
                            action="/_fixtures/boekingen"
                            method="get"
                            className="flex flex-col gap-2 sm:flex-row"
                            role="search"
                        >
                            <BoekjaarSelect boekjaren={boekjaren} />
                            <InputGroup className="sm:w-72">
                                <InputGroupAddon>
                                    <SearchIcon />
                                </InputGroupAddon>
                                <InputGroupInput
                                    type="search"
                                    name="zoek"
                                    defaultValue={search}
                                    aria-label={t.boekingen.searchIn(year)}
                                    placeholder={t.boekingen.search}
                                />
                            </InputGroup>
                        </Form>
                        <Field orientation="horizontal" className="w-auto md:ml-auto">
                            <Switch
                                id="hide-corrected"
                                checked={hideCorrected}
                                onCheckedChange={(checked) =>
                                    router.get('/_fixtures/boekingen', checked ? { verberg: 1 } : {}, {
                                        preserveScroll: true,
                                    })
                                }
                            />
                            <FieldLabel htmlFor="hide-corrected" className="font-normal">
                                {t.boekingen.hideCorrected}
                            </FieldLabel>
                        </Field>
                    </div>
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
                                    {canBook && (
                                        <TableHead scope="col">
                                            <span className="sr-only">{t.common.actions}</span>
                                        </TableHead>
                                    )}
                                </TableRow>
                            </TableHeader>
                            <TableBody>
                                {entries.map((entry) => {
                                    const paired = Boolean(entry.reverses ?? entry.correctedBy);
                                    return (
                                        <TableRow
                                            key={entry.number}
                                            className={paired ? 'text-muted-foreground' : undefined}
                                        >
                                            <TableCell className="hidden font-medium tabular-nums sm:table-cell">
                                                <Link
                                                    href={`/_fixtures/boekingen/${entry.number}`}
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
                                                        href={`/_fixtures/boekingen/${entry.number}`}
                                                        className="font-medium text-foreground underline-offset-4 hover:underline"
                                                        aria-label={t.rekening.openEntry(entry.number)}
                                                    >
                                                        {entry.number}
                                                    </Link>{' '}
                                                    · {format.date(entry.date)}
                                                </div>
                                                <div className="flex flex-wrap items-center gap-2">
                                                    {entry.description}
                                                    {(entry.corrects ?? entry.reverses) && (
                                                        <Badge variant="secondary">
                                                            <Undo2Icon />
                                                            {t.boekingen.correction}
                                                        </Badge>
                                                    )}
                                                </div>
                                                {entry.corrects && (
                                                    <div className="text-muted-foreground">
                                                        {t.boekingen.corrects(entry.corrects)}
                                                    </div>
                                                )}
                                                {entry.reverses && <div>{t.boekingen.reverses(entry.reverses)}</div>}
                                                {entry.correctedBy && (
                                                    <div>{t.boekingen.correctedBy(entry.correctedBy)}</div>
                                                )}
                                            </TableCell>
                                            <TableCell className="hidden md:table-cell">
                                                {entry.kostenplaats ?? ''}
                                            </TableCell>
                                            <TableCell className="text-right tabular-nums">
                                                {format.money(entry.cents)}
                                            </TableCell>
                                            {canBook && (
                                                <TableCell className={rowActionsCell}>
                                                    <DropdownMenu>
                                                        <DropdownMenuTrigger
                                                            render={
                                                                <Button
                                                                    variant="ghost"
                                                                    size="icon"
                                                                    aria-label={t.common.actionsFor(entry.number)}
                                                                />
                                                            }
                                                        >
                                                            <MoreHorizontalIcon />
                                                        </DropdownMenuTrigger>
                                                        <DropdownMenuContent align="end" className="w-40">
                                                            <DropdownMenuItem
                                                                disabled={paired}
                                                                onClick={() =>
                                                                    router.visit(
                                                                        `/_fixtures/boekingen/nieuw?correctie=${entry.number}`,
                                                                    )
                                                                }
                                                            >
                                                                <Undo2Icon />
                                                                {t.boekingen.correct}
                                                            </DropdownMenuItem>
                                                            <DropdownMenuItem
                                                                onClick={() =>
                                                                    router.visit(
                                                                        '/_fixtures/boekingen/nieuw?state=balanced',
                                                                    )
                                                                }
                                                            >
                                                                <CopyIcon />
                                                                {t.boekingen.copy}
                                                            </DropdownMenuItem>
                                                        </DropdownMenuContent>
                                                    </DropdownMenu>
                                                </TableCell>
                                            )}
                                        </TableRow>
                                    );
                                })}
                            </TableBody>
                        </Table>
                    </div>
                    <div className="flex flex-col items-center gap-2 sm:flex-row sm:justify-between">
                        <p className="text-sm text-muted-foreground">{t.boekingen.count(page.total)}</p>
                        <Pagination className="mx-0 w-auto">
                            <PaginationContent>
                                <PaginationItem>
                                    <PaginationPrevious href="?page=1" aria-disabled />
                                </PaginationItem>
                                {Array.from({ length: page.last }, (_, i) => i + 1).map((number) => (
                                    <PaginationItem key={number}>
                                        <PaginationLink href={`?page=${number}`} isActive={number === page.current}>
                                            {number}
                                        </PaginationLink>
                                    </PaginationItem>
                                ))}
                                <PaginationItem>
                                    <PaginationNext href={`?page=${page.current + 1}`} />
                                </PaginationItem>
                            </PaginationContent>
                        </Pagination>
                    </div>
                </div>
            )}
        </Page>
    );
}
