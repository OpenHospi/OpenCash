// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { useForm } from '@inertiajs/react';
import { CircleCheckIcon, NotebookPenIcon, TriangleAlertIcon, UploadIcon } from 'lucide-react';
import { useState } from 'react';

import { type Account, AccountSearch } from '@/components/AccountSearch';
import { FormDialog } from '@/components/form-dialog';
import { type Numbered, NumberedSelect } from '@/components/numbered-select';
import { Page } from '@/components/page';
import { RowActions, type RowDialog, rowActionsCell } from '@/components/row-actions';
import { SubkostenplaatsSelect, type Subkostenplaatsen } from '@/components/subkostenplaats-select';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { cn } from 'cn';
import { bankTransactionFamilyLabel, useFormat, useMessages, validationMessage } from '@/lang';

interface BankAccount {
    id: number;
    name: string;
    iban: string;
    open: number;
    figures: { statement: string; bank: number; ledger: number; difference: number; gap: boolean } | null;
}

interface Proposal {
    account: number;
    kostenplaats: number | null;
    subkostenplaats: number | null;
}

interface Line {
    id: number;
    account: string;
    date: string;
    counterparty: string | null;
    iban: string | null;
    description: string;
    code: string | null;
    cents: number;
    proposal: Proposal | null;
}

type LedgerAccount = Account & { parked: boolean };

interface Props {
    canBook: boolean;
    accounts: BankAccount[];
    lines: Line[];
    parked: number;
    ledgerAccounts: LedgerAccount[];
    kostenplaatsen: Numbered[];
    subkostenplaatsen: Subkostenplaatsen;
}

const TE_VERWERKEN = '/te-verwerken';

// The imported bank lines that wait for a booking, under each bank account's bank and ledger
// balance (docs/ARCHITECTURE.md 6). Only the penningmeester uploads and books.
export default function TeVerwerken({ canBook, accounts, lines, parked, ...choices }: Props) {
    const t = useMessages();
    const v = t.teVerwerken;
    const format = useFormat();

    return (
        <Page
            title={t.navigation.teVerwerken}
            crumbs={[{ label: t.navigation.boekingen, href: '/boekingen' }]}
            action={canBook && accounts.length > 0 && <Upload />}
        >
            {parked !== 0 && (
                <Alert>
                    <TriangleAlertIcon />
                    <AlertDescription>{v.parked(format.money(parked))}</AlertDescription>
                </Alert>
            )}
            {accounts.length === 0 ? (
                <p className="text-sm text-muted-foreground">{v.noAccounts}</p>
            ) : (
                <div className="grid gap-4 lg:grid-cols-2">
                    {accounts.map((account) => (
                        <Card key={account.id}>
                            <CardHeader>
                                <CardTitle>{account.name}</CardTitle>
                                <CardDescription className="tabular-nums">{account.iban}</CardDescription>
                                {account.figures && (
                                    <CardAction>
                                        {account.figures.difference === 0 ? (
                                            <Badge variant="outline">
                                                <CircleCheckIcon />
                                                {v.balanced}
                                            </Badge>
                                        ) : (
                                            <Badge className="bg-brand-accent text-on-brand-accent">
                                                <TriangleAlertIcon />
                                                {v.openLines(account.open)}
                                            </Badge>
                                        )}
                                    </CardAction>
                                )}
                            </CardHeader>
                            <CardContent>
                                {account.figures ? (
                                    <>
                                        <dl className="grid grid-cols-3 gap-2 text-sm">
                                            <div>
                                                <dt className="text-muted-foreground">{v.bank}</dt>
                                                <dd className="font-medium tabular-nums">
                                                    {format.money(account.figures.bank)}
                                                </dd>
                                            </div>
                                            <div>
                                                <dt className="text-muted-foreground">{v.ledger}</dt>
                                                <dd className="font-medium tabular-nums">
                                                    {format.money(account.figures.ledger)}
                                                </dd>
                                            </div>
                                            <div>
                                                <dt className="text-muted-foreground">{v.difference}</dt>
                                                <dd className="font-medium tabular-nums">
                                                    {format.money(account.figures.difference)}
                                                </dd>
                                            </div>
                                        </dl>
                                        <p className="mt-3 text-sm text-muted-foreground">
                                            {v.statement(format.date(account.figures.statement))}
                                        </p>
                                        {account.figures.gap && (
                                            <p className="mt-1 flex items-center gap-1 text-sm">
                                                <TriangleAlertIcon className="size-4" aria-hidden />
                                                {v.gap}
                                            </p>
                                        )}
                                    </>
                                ) : (
                                    <p className="text-sm text-muted-foreground">{v.noStatement}</p>
                                )}
                            </CardContent>
                        </Card>
                    ))}
                </div>
            )}
            {lines.length > 0 && (
                <div className="overflow-x-auto rounded-lg border">
                    <Table>
                        <TableCaption className="sr-only">{v.caption}</TableCaption>
                        <TableHeader className="bg-muted">
                            <TableRow>
                                <TableHead scope="col" className="hidden sm:table-cell">
                                    {t.common.date}
                                </TableHead>
                                <TableHead scope="col">{v.counterparty}</TableHead>
                                <TableHead scope="col" className="text-right">
                                    {t.common.amount}
                                </TableHead>
                                <TableHead scope="col" className="hidden md:table-cell">
                                    {v.proposal}
                                </TableHead>
                                {canBook && (
                                    <TableHead scope="col">
                                        <span className="sr-only">{t.common.actions}</span>
                                    </TableHead>
                                )}
                            </TableRow>
                        </TableHeader>
                        <TableBody>
                            {lines.map((line) => {
                                const proposed = choices.ledgerAccounts.find(
                                    (account) => account.value === line.proposal?.account,
                                );
                                const place = choices.kostenplaatsen.find(
                                    (item) => item.value === String(line.proposal?.kostenplaats),
                                );
                                const who = line.counterparty ?? line.iban ?? v.unknownCounterparty;
                                return (
                                    <TableRow key={line.id}>
                                        <TableCell className="hidden tabular-nums sm:table-cell">
                                            {format.date(line.date)}
                                        </TableCell>
                                        <TableCell className="whitespace-normal">
                                            <div className="font-medium">{who}</div>
                                            <div className="text-muted-foreground">
                                                {line.description ||
                                                    (line.code && bankTransactionFamilyLabel(t, line.code))}
                                            </div>
                                            <div className="text-muted-foreground tabular-nums sm:hidden">
                                                {format.date(line.date)}
                                            </div>
                                            {proposed && (
                                                <div className="text-muted-foreground md:hidden">
                                                    {proposed.number} {proposed.name}
                                                </div>
                                            )}
                                        </TableCell>
                                        <TableCell className="text-right tabular-nums">
                                            {format.money(line.cents)}
                                        </TableCell>
                                        <TableCell className="hidden md:table-cell">
                                            {proposed ? (
                                                <>
                                                    <div>
                                                        {proposed.number} {proposed.name}
                                                    </div>
                                                    {place && (
                                                        <div className="text-muted-foreground">
                                                            {place.number} {place.name}
                                                        </div>
                                                    )}
                                                </>
                                            ) : (
                                                <span className="text-muted-foreground">{v.noProposal}</span>
                                            )}
                                        </TableCell>
                                        {canBook && (
                                            <TableCell className={cn(rowActionsCell, 'text-right')}>
                                                <RowActions
                                                    name={who}
                                                    actions={[
                                                        {
                                                            label: v.book,
                                                            icon: NotebookPenIcon,
                                                            dialog: (dialog) => (
                                                                <Book line={line} who={who} {...choices} {...dialog} />
                                                            ),
                                                        },
                                                    ]}
                                                />
                                            </TableCell>
                                        )}
                                    </TableRow>
                                );
                            })}
                        </TableBody>
                    </Table>
                </div>
            )}
        </Page>
    );
}

/** Uploads one camt.053 statement file; its new lines join the list. */
function Upload() {
    const t = useMessages();
    const v = t.teVerwerken;
    const [open, setOpen] = useState(false);
    const form = useForm<{ file: File | null }>({ file: null });

    return (
        <FormDialog
            open={open}
            onOpenChange={(next) => {
                setOpen(next);
                if (!next) form.reset();
            }}
            trigger={
                <Button>
                    <UploadIcon data-icon="inline-start" />
                    {v.upload}
                </Button>
            }
            title={v.uploadTitle}
            line={v.uploadLine}
            submit={v.upload}
            onSubmit={() => form.post(TE_VERWERKEN, { onSuccess: () => setOpen(false) })}
        >
            <Field data-invalid={form.errors.file ? true : undefined}>
                <FieldLabel htmlFor="statement">{t.common.file}</FieldLabel>
                <Input
                    id="statement"
                    type="file"
                    accept=".xml,application/xml,text/xml"
                    required
                    aria-invalid={form.errors.file ? true : undefined}
                    onChange={(event) => form.setData('file', event.currentTarget.files?.[0] ?? null)}
                />
                <FieldError>{form.errors.file && validationMessage(t, form.errors.file)}</FieldError>
            </Field>
        </FormDialog>
    );
}

type BookProps = RowDialog & {
    line: Line;
    who: string;
    ledgerAccounts: LedgerAccount[];
    kostenplaatsen: Numbered[];
    subkostenplaatsen: Subkostenplaatsen;
};

/** Books a line: the proposal filled in, which the penningmeester confirms or changes. */
function Book({ line, who, ledgerAccounts, kostenplaatsen, subkostenplaatsen, ...dialog }: BookProps) {
    const t = useMessages();
    const v = t.teVerwerken;
    const format = useFormat();
    const proposal = line.proposal;
    const form = useForm({
        account: proposal ? String(proposal.account) : '',
        kostenplaats: proposal?.kostenplaats ? String(proposal.kostenplaats) : '',
        subkostenplaats: proposal?.subkostenplaats ? String(proposal.subkostenplaats) : '',
        description: [line.counterparty, line.description].filter(Boolean).join(' ').slice(0, 500),
    });
    const chosen = ledgerAccounts.find((account) => String(account.value) === form.data.account);
    const error = (field: string) => {
        const key = form.errors[field as keyof typeof form.errors] ?? form.errors[`lines.0.${field}` as never];
        return key && validationMessage(t, key);
    };
    const result = chosen?.kind === 'baten' || chosen?.kind === 'lasten';

    return (
        <FormDialog
            {...dialog}
            title={v.bookTitle(who)}
            line={`${format.date(line.date)} · ${format.money(line.cents)}`}
            submit={v.book}
            onSubmit={() => {
                form.transform((data) => ({
                    ...data,
                    kostenplaats: data.kostenplaats || null,
                    subkostenplaats: data.subkostenplaats || null,
                }));
                form.post(`${TE_VERWERKEN}/${line.id}/boeking`, {
                    preserveScroll: true,
                    onSuccess: () => dialog.onOpenChange(false),
                });
            }}
        >
            <AccountSearch
                name="account"
                label={v.account}
                accounts={ledgerAccounts}
                defaultNumber={ledgerAccounts.find((account) => account.value === proposal?.account)?.number}
                error={error('account') || error('date') || undefined}
                onAccount={(account) => form.setData('account', account ? String(account.value) : '')}
            />
            {chosen?.parked && (
                <Alert>
                    <TriangleAlertIcon />
                    <AlertDescription>{v.parkedWarning}</AlertDescription>
                </Alert>
            )}
            {result && (
                <>
                    <NumberedSelect
                        id={`kostenplaats-${line.id}`}
                        name="kostenplaats"
                        label={t.common.kostenplaats}
                        items={kostenplaatsen}
                        defaultValue={form.data.kostenplaats}
                        optional
                        onValue={(value) =>
                            form.setData((data) => ({ ...data, kostenplaats: value, subkostenplaats: '' }))
                        }
                    />
                    {error('kostenplaats') && <FieldError>{error('kostenplaats')}</FieldError>}
                    {subkostenplaatsen && form.data.kostenplaats && (
                        <SubkostenplaatsSelect
                            key={form.data.kostenplaats}
                            id={`subkostenplaats-${line.id}`}
                            name="subkostenplaats"
                            kostenplaats={form.data.kostenplaats}
                            subkostenplaatsen={subkostenplaatsen}
                            defaultValue={form.data.subkostenplaats}
                            onValue={(value) => form.setData('subkostenplaats', value)}
                        />
                    )}
                </>
            )}
            <Field data-invalid={error('description') ? true : undefined}>
                <FieldLabel htmlFor={`description-${line.id}`}>{t.common.description}</FieldLabel>
                <Input
                    id={`description-${line.id}`}
                    value={form.data.description}
                    maxLength={500}
                    required
                    onChange={(event) => form.setData('description', event.currentTarget.value)}
                />
                <FieldError>{error('description')}</FieldError>
            </Field>
        </FormDialog>
    );
}
