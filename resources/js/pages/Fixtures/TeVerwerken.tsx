// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import {
    CircleCheckIcon,
    CopyCheckIcon,
    CopyXIcon,
    LandmarkIcon,
    NotebookPenIcon,
    TriangleAlertIcon,
    UploadIcon,
} from 'lucide-react';

import type { BankChoices, BankLine } from '@/components/bank-line-dialog';
import { CongressusInvoices, type InvoiceProposal, type Receivables } from '@/components/congressus-invoices';
import { Collection } from '@/components/congressus-collection';
import { FormDialog } from '@/components/form-dialog';
import { Page } from '@/components/page';
import { PossibleDuplicate } from '@/components/possible-duplicate';
import { RowActions, rowActionsCell } from '@/components/row-actions';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { cn } from 'cn';
import { useFormat, useMessages } from '@/lang';

interface BankAccount {
    name: string;
    iban: string;
    statement: string;
    bank: number;
    ledger: number;
    difference: number;
}

interface Line {
    id: number;
    date: string;
    counterparty: string;
    description: string;
    cents: number;
    proposal: { account: string; kostenplaats: string | null; subkostenplaats: string | null } | null;
    possibleDuplicate?: boolean;
    congressus?: BankLine['congressus'];
}

// The imported bank lines that wait for a booking, under each account's bank and ledger balance.
export default function TeVerwerken({
    canBook,
    accounts,
    lines,
    invoices,
    receivables,
    ...choices
}: BankChoices & {
    canBook: boolean;
    accounts: BankAccount[];
    lines: Line[];
    invoices: InvoiceProposal[];
    receivables: Receivables;
}) {
    const t = useMessages();
    const format = useFormat();

    return (
        <Page
            title={t.navigation.teVerwerken}
            crumbs={[{ label: t.navigation.boekingen, href: '/_fixtures/boekingen' }]}
            action={
                canBook && (
                    <FormDialog
                        trigger={
                            <Button>
                                <UploadIcon data-icon="inline-start" />
                                {t.teVerwerken.upload}
                            </Button>
                        }
                        title={t.teVerwerken.uploadTitle}
                        line={t.teVerwerken.uploadLine}
                        submit={t.teVerwerken.upload}
                    >
                        <Field>
                            <FieldLabel htmlFor="statement">{t.common.file}</FieldLabel>
                            <Input id="statement" type="file" accept=".xml,.zip" required />
                        </Field>
                    </FormDialog>
                )
            }
        >
            <div className="grid gap-4 lg:grid-cols-2">
                {accounts.map((account) => (
                    <Card key={account.iban}>
                        <CardHeader>
                            <CardTitle>{account.name}</CardTitle>
                            <CardDescription className="tabular-nums">{account.iban}</CardDescription>
                            <CardAction>
                                {account.difference === 0 ? (
                                    <Badge variant="outline">
                                        <CircleCheckIcon />
                                        {t.teVerwerken.balanced}
                                    </Badge>
                                ) : (
                                    <Badge className="bg-brand-accent text-on-brand-accent">
                                        <TriangleAlertIcon />
                                        {t.teVerwerken.difference}
                                    </Badge>
                                )}
                            </CardAction>
                        </CardHeader>
                        <CardContent>
                            <dl className="grid grid-cols-3 gap-2 text-sm">
                                <div>
                                    <dt className="text-muted-foreground">{t.teVerwerken.bank}</dt>
                                    <dd className="font-medium tabular-nums">{format.money(account.bank)}</dd>
                                </div>
                                <div>
                                    <dt className="text-muted-foreground">{t.teVerwerken.ledger}</dt>
                                    <dd className="font-medium tabular-nums">{format.money(account.ledger)}</dd>
                                </div>
                                <div>
                                    <dt className="text-muted-foreground">{t.teVerwerken.difference}</dt>
                                    <dd className="font-medium tabular-nums">{format.money(account.difference)}</dd>
                                </div>
                            </dl>
                            <p className="mt-3 text-sm text-muted-foreground">
                                {t.teVerwerken.statement(format.date(account.statement))}
                            </p>
                        </CardContent>
                    </Card>
                ))}
            </div>
            <div className="overflow-x-auto rounded-lg border">
                <Table>
                    <TableCaption className="sr-only">{t.teVerwerken.caption}</TableCaption>
                    <TableHeader className="bg-muted">
                        <TableRow>
                            <TableHead scope="col" className="hidden sm:table-cell">
                                {t.common.date}
                            </TableHead>
                            <TableHead scope="col">{t.teVerwerken.counterparty}</TableHead>
                            <TableHead scope="col" className="text-right">
                                {t.common.amount}
                            </TableHead>
                            <TableHead scope="col" className="hidden md:table-cell">
                                {t.teVerwerken.proposal}
                            </TableHead>
                            <TableHead scope="col">
                                <span className="sr-only">{t.common.actions}</span>
                            </TableHead>
                        </TableRow>
                    </TableHeader>
                    <TableBody>
                        {lines.map((line) => (
                            <TableRow key={line.id}>
                                <TableCell className="hidden tabular-nums sm:table-cell">
                                    {format.date(line.date)}
                                </TableCell>
                                <TableCell className="whitespace-normal">
                                    <div className="font-medium">{line.counterparty}</div>
                                    {line.possibleDuplicate && <PossibleDuplicate />}
                                    <div className="text-muted-foreground">{line.description}</div>
                                    <div className="text-muted-foreground tabular-nums sm:hidden">
                                        {format.date(line.date)}
                                    </div>
                                    {line.proposal && (
                                        <div className="text-muted-foreground md:hidden">{line.proposal.account}</div>
                                    )}
                                </TableCell>
                                <TableCell className="text-right tabular-nums">{format.money(line.cents)}</TableCell>
                                <TableCell className="hidden md:table-cell">
                                    {line.congressus ? (
                                        <Collection collection={line.congressus} />
                                    ) : line.proposal ? (
                                        <>
                                            <div>{line.proposal.account}</div>
                                            {line.proposal.kostenplaats && (
                                                <div className="text-muted-foreground">
                                                    {[line.proposal.kostenplaats, line.proposal.subkostenplaats]
                                                        .filter(Boolean)
                                                        .join(' · ')}
                                                </div>
                                            )}
                                        </>
                                    ) : (
                                        <span className="text-muted-foreground">{t.teVerwerken.noProposal}</span>
                                    )}
                                </TableCell>
                                <TableCell className={cn(rowActionsCell, 'text-right')}>
                                    {canBook && (
                                        <RowActions
                                            name={line.counterparty}
                                            actions={[
                                                ...(line.congressus?.difference === 0
                                                    ? [
                                                          {
                                                              label: line.congressus.storno
                                                                  ? t.teVerwerken.bookStorno
                                                                  : t.teVerwerken.bookCollection,
                                                              icon: LandmarkIcon,
                                                              onSelect: () => undefined,
                                                          },
                                                      ]
                                                    : []),
                                                {
                                                    label: t.teVerwerken.book,
                                                    icon: NotebookPenIcon,
                                                    onSelect: () => undefined,
                                                },
                                                ...(line.possibleDuplicate
                                                    ? [
                                                          {
                                                              label: t.teVerwerken.keepBoth,
                                                              icon: CopyCheckIcon,
                                                              onSelect: () => undefined,
                                                          },
                                                          {
                                                              label: t.teVerwerken.confirmDuplicate,
                                                              icon: CopyXIcon,
                                                              destructive: true,
                                                              onSelect: () => undefined,
                                                          },
                                                      ]
                                                    : []),
                                            ]}
                                        />
                                    )}
                                </TableCell>
                            </TableRow>
                        ))}
                    </TableBody>
                </Table>
            </div>
            <CongressusInvoices invoices={invoices} receivables={receivables} canBook={canBook} {...choices} />
        </Page>
    );
}
