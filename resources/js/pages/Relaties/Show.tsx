// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, router } from '@inertiajs/react';
import { PencilIcon, UserXIcon } from 'lucide-react';

import { FormDialog } from '@/components/form-dialog';
import { Page } from '@/components/page';
import { type RelatieFields, RelatieDialog } from '@/components/relatie-dialog';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useFormat, useMessages } from '@/lang';
import type { Open } from '@/pages/Relaties/Index';

/** A line of the relatie's history. */
interface Line {
    entry: number | null;
    number: number | null;
    date: string;
    description: string;
    /** The account as "1300 Debiteuren", or null for one no longer in the chart. */
    account: string | null;
    /** Cents, debit positive and credit negative. */
    cents: number;
}

interface Props {
    relatie: RelatieFields & { inactive: boolean; member: boolean; memberNumber: string | null };
    open: Open;
    lines: Line[];
    canConfigure: boolean;
}

/** Shows a relatie with what it owes and is owed today and every line that names it (#973). */
export default function Show({ relatie, open, lines, canConfigure }: Props) {
    const t = useMessages();
    const r = t.relaties;
    const n = t.newBooking;
    const { date, money } = useFormat();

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
                    <div className="flex gap-2">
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
                            onSubmit={() => router.delete(`/relaties/${relatie.id}`, { preserveScroll: true })}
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
            <dl className="grid max-w-md grid-cols-2 gap-x-6 gap-y-1">
                <dt className="text-muted-foreground">{r.receivable}</dt>
                <dd className="text-right tabular-nums">{money(open.receivable)}</dd>
                <dt className="text-muted-foreground">{r.payable}</dt>
                <dd className="text-right tabular-nums">{money(open.payable)}</dd>
            </dl>
            <h2 className="text-lg font-semibold">{r.history}</h2>
            {lines.length === 0 ? (
                <p className="text-muted-foreground">{r.noHistory}</p>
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
                                <TableHead scope="col" className="text-right">
                                    {n.debit}
                                </TableHead>
                                <TableHead scope="col" className="text-right">
                                    {n.credit}
                                </TableHead>
                            </TableRow>
                        </TableHeader>
                        <TableBody>
                            {lines.map((line, index) => (
                                <TableRow key={`${line.entry}-${index}`}>
                                    <TableCell className="tabular-nums">{date(line.date)}</TableCell>
                                    <TableCell className="whitespace-normal">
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
                                    </TableCell>
                                    <TableCell className="hidden md:table-cell">{line.account}</TableCell>
                                    <TableCell className="text-right tabular-nums">
                                        {line.cents > 0 ? money(line.cents) : ''}
                                    </TableCell>
                                    <TableCell className="text-right tabular-nums">
                                        {line.cents < 0 ? money(-line.cents) : ''}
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
