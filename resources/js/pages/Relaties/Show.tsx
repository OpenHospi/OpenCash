// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, router } from '@inertiajs/react';
import { PaperclipIcon, PencilIcon, SearchIcon, UserXIcon } from 'lucide-react';

import { FormDialog } from '@/components/form-dialog';
import { Page } from '@/components/page';
import { type RelatieFields, RelatieDialog } from '@/components/relatie-dialog';
import { Badge } from '@/components/ui/badge';
import { Button, buttonVariants } from '@/components/ui/button';
import { Card, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, FieldLabel } from '@/components/ui/field';
import { InputGroup, InputGroupAddon, InputGroupInput } from '@/components/ui/input-group';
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
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip';
import { useFormat, useMessages } from '@/lang';
import { Form } from '@/lib/form';
import type { Open } from '@/pages/Relaties/Index';

/** A line of the relatie's history. */
interface Line {
    entry: number | null;
    /** The number of its entry in its boekjaar, as "2026-0042"; null for a line of the XAF. */
    number: string | null;
    date: string;
    description: string;
    /** The account as "1300 Debiteuren", or null for one no longer in the chart. */
    account: string | null;
    /** Cents, debit positive and credit negative. */
    cents: number;
    /** The saldo of the relatie after this line, in cents, as the server summed it. */
    saldo: number;
    /** The documents of its entry, by id and file name. */
    documents: { id: number; name: string }[];
}

interface Props {
    relatie: RelatieFields & { inactive: boolean; member: boolean; memberNumber: string | null };
    open: Open;
    lines: Line[];
    /** The debit, the credit and the debit minus the credit of the lines shown, in cents. */
    totals: { debit: number; credit: number; net: number };
    /** The boekjaren that hold a line of the relatie, the newest first. */
    years: { id: number; label: string }[];
    query: { boekjaar: number | null; zoek: string | null };
    canConfigure: boolean;
}

const ALL = 'alle';

/** Shows a relatie with what it owes and is owed today and every line that names it (#973). */
export default function Show({ relatie, open, lines, totals, years, query, canConfigure }: Props) {
    const t = useMessages();
    const r = t.relaties;
    const n = t.newBooking;
    const { date, money, signed } = useFormat();
    const href = `/relaties/${relatie.id}`;
    const yearItems = [
        { value: ALL, label: r.allYears },
        ...years.map((year) => ({ value: String(year.id), label: year.label })),
    ];
    const figures = [
        { label: r.receivable, value: money(open.receivable) },
        { label: r.payable, value: money(open.payable) },
    ];

    return (
        <Page
            title={relatie.name}
            personal
            crumbs={[{ label: t.navigation.relaties, href: '/relaties' }]}
            line={[r.kinds[relatie.kind], relatie.memberNumber && r.memberNumber(relatie.memberNumber), relatie.iban]
                .filter(Boolean)
                .join(' · ')}
            action={
                canConfigure && (
                    <div className="flex flex-wrap gap-2">
                        <RelatieDialog
                            relatie={relatie}
                            trigger={
                                <Button variant="outline">
                                    <PencilIcon data-icon="inline-start" />
                                    {r.edit}
                                </Button>
                            }
                        />
                        <FormDialog
                            trigger={
                                <Button variant="outline">
                                    <UserXIcon data-icon="inline-start" />
                                    {r.forget}
                                </Button>
                            }
                            title={r.forget}
                            line={r.forgetLine}
                            submit={r.forget}
                            onSubmit={() => router.delete(href, { preserveScroll: true })}
                        />
                    </div>
                )
            }
        >
            {relatie.inactive && (
                <Badge variant="outline" className="self-start">
                    {r.inactive}
                </Badge>
            )}
            <div className="grid max-w-2xl grid-cols-2 gap-2 sm:gap-4">
                {figures.map((figure) => (
                    <Card key={figure.label} size="sm">
                        <CardHeader>
                            <CardDescription>{figure.label}</CardDescription>
                            <CardTitle className="text-base font-semibold tabular-nums sm:text-2xl">
                                {figure.value}
                            </CardTitle>
                        </CardHeader>
                    </Card>
                ))}
            </div>
            <h2 className="text-lg font-semibold">{r.history}</h2>
            {years.length === 0 ? (
                <p className="text-muted-foreground">{r.noHistory}</p>
            ) : (
                <>
                    <div className="flex flex-wrap items-center gap-x-6 gap-y-3">
                        <Field className="w-auto">
                            <FieldLabel htmlFor="boekjaar" className="sr-only">
                                {r.boekjaar}
                            </FieldLabel>
                            <Select
                                value={query.boekjaar === null ? ALL : String(query.boekjaar)}
                                items={yearItems}
                                onValueChange={(value: string | null) =>
                                    value &&
                                    router.get(
                                        href,
                                        {
                                            ...(value === ALL ? {} : { boekjaar: value }),
                                            ...(query.zoek ? { zoek: query.zoek } : {}),
                                        },
                                        { preserveScroll: true },
                                    )
                                }
                            >
                                <SelectTrigger id="boekjaar" className="w-full sm:w-44">
                                    <SelectValue />
                                </SelectTrigger>
                                <SelectContent>
                                    {yearItems.map((item) => (
                                        <SelectItem key={item.value} value={item.value}>
                                            {item.label}
                                        </SelectItem>
                                    ))}
                                </SelectContent>
                            </Select>
                        </Field>
                        <Form action={href} method="get" role="search" className="w-full sm:w-72">
                            {query.boekjaar !== null && <input type="hidden" name="boekjaar" value={query.boekjaar} />}
                            <InputGroup>
                                <InputGroupAddon>
                                    <SearchIcon />
                                </InputGroupAddon>
                                <InputGroupInput
                                    type="search"
                                    name="zoek"
                                    defaultValue={query.zoek ?? ''}
                                    aria-label={r.searchLines}
                                    placeholder={r.searchLines}
                                />
                            </InputGroup>
                        </Form>
                    </div>
                    {lines.length === 0 ? (
                        <p className="text-muted-foreground">{r.noLines}</p>
                    ) : (
                        <div className="overflow-x-auto rounded-lg border">
                            <Table>
                                <TableCaption className="sr-only">{r.history}</TableCaption>
                                <TableHeader className="bg-muted">
                                    <TableRow>
                                        <TableHead scope="col">{t.common.date}</TableHead>
                                        <TableHead scope="col">{t.common.description}</TableHead>
                                        <TableHead scope="col" className="hidden md:table-cell">
                                            {n.account}
                                        </TableHead>
                                        <TableHead scope="col" className="hidden text-right sm:table-cell">
                                            {n.debit}
                                        </TableHead>
                                        <TableHead scope="col" className="hidden text-right sm:table-cell">
                                            {n.credit}
                                        </TableHead>
                                        <TableHead scope="col" className="text-right sm:hidden">
                                            {t.common.amount}
                                        </TableHead>
                                        <TableHead scope="col" className="hidden text-right md:table-cell">
                                            {r.saldo}
                                        </TableHead>
                                    </TableRow>
                                </TableHeader>
                                <TableBody>
                                    {lines.map((line, index) => (
                                        <TableRow key={`${line.entry}-${index}`}>
                                            <TableCell className="tabular-nums">{date(line.date)}</TableCell>
                                            <TableCell className="whitespace-normal">
                                                <div className="flex items-center gap-1">
                                                    {line.entry === null ? (
                                                        line.description
                                                    ) : (
                                                        <Link
                                                            href={`/boekingen/${line.entry}`}
                                                            className="underline-offset-4 hover:underline"
                                                        >
                                                            {line.description}
                                                        </Link>
                                                    )}
                                                    {line.documents.map((document) => (
                                                        <Tooltip key={document.id}>
                                                            <TooltipTrigger
                                                                render={
                                                                    <a
                                                                        href={`/documenten/${document.id}/bestand`}
                                                                        target="_blank"
                                                                        rel="noopener"
                                                                        className={buttonVariants({
                                                                            variant: 'ghost',
                                                                            size: 'icon-sm',
                                                                        })}
                                                                        aria-label={r.document(document.name)}
                                                                    />
                                                                }
                                                            >
                                                                <PaperclipIcon />
                                                            </TooltipTrigger>
                                                            <TooltipContent>{document.name}</TooltipContent>
                                                        </Tooltip>
                                                    ))}
                                                </div>
                                            </TableCell>
                                            <TableCell className="hidden md:table-cell">{line.account}</TableCell>
                                            <TableCell className="hidden text-right tabular-nums sm:table-cell">
                                                {line.cents > 0 ? money(line.cents) : ''}
                                            </TableCell>
                                            <TableCell className="hidden text-right tabular-nums sm:table-cell">
                                                {line.cents < 0 ? money(-line.cents) : ''}
                                            </TableCell>
                                            <TableCell className="text-right tabular-nums sm:hidden">
                                                {signed(line.cents)}
                                            </TableCell>
                                            <TableCell className="hidden text-right tabular-nums md:table-cell">
                                                {signed(line.saldo)}
                                            </TableCell>
                                        </TableRow>
                                    ))}
                                </TableBody>
                                <TableFooter>
                                    <TableRow>
                                        <TableHead scope="row" colSpan={2} className="md:hidden">
                                            {r.total}
                                        </TableHead>
                                        <TableHead scope="row" colSpan={3} className="hidden md:table-cell">
                                            {r.total}
                                        </TableHead>
                                        <TableCell className="hidden text-right tabular-nums sm:table-cell">
                                            {money(totals.debit)}
                                        </TableCell>
                                        <TableCell className="hidden text-right tabular-nums sm:table-cell">
                                            {money(totals.credit)}
                                        </TableCell>
                                        <TableCell className="text-right tabular-nums sm:hidden">
                                            {signed(totals.net)}
                                        </TableCell>
                                        <TableCell className="hidden md:table-cell" />
                                    </TableRow>
                                </TableFooter>
                            </Table>
                        </div>
                    )}
                </>
            )}
        </Page>
    );
}
