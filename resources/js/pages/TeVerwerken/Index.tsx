// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, router, usePage } from '@inertiajs/react';
import {
    CheckIcon,
    CircleCheckIcon,
    CopyCheckIcon,
    CopyXIcon,
    LandmarkIcon,
    NotebookPenIcon,
    RepeatIcon,
    SkipForwardIcon,
    TriangleAlertIcon,
    UploadIcon,
} from 'lucide-react';
import { useState } from 'react';

import type { AssetSettings } from '@/components/asset-line';
import { BankLogo } from '@/components/bank-logo';
import { type BankLine, BankLineDialog, type LedgerAccount } from '@/components/bank-line-dialog';
import { type PontoConsent, PontoConsentBanner } from '@/components/ponto-consent-banner';
import { Collection } from '@/components/congressus-collection';
import { CongressusInvoices, type InvoiceProposal, type Receivables } from '@/components/congressus-invoices';
import { type ForeignLine, ForeignLines } from '@/components/foreign-lines';
import { FormDialog } from '@/components/form-dialog';
import { type MollieDay, MollieDays } from '@/components/mollie-days';
import {
    type MollieInvoice,
    MollieInvoices,
    MollieRefused,
    type MollieRefusedMovement,
} from '@/components/mollie-invoices';
import { type MollieSettlement, MollieSettlements } from '@/components/mollie-settlements';
import type { Numbered } from '@/components/numbered-select';
import { Page } from '@/components/page';
import { PossibleDuplicate } from '@/components/possible-duplicate';
import { type RowAction, RowActions, rowActionsCell } from '@/components/row-actions';
import type { Recurring } from '@/pages/Boekingen/Terugkerend';
import type { Subkostenplaatsen } from '@/components/subkostenplaats-select';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Button, buttonVariants } from '@/components/ui/button';
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { cn } from 'cn';
import { bankTransactionFamilyLabel, useFormat, useMessages, validationMessage } from '@/lang';
import { useForm } from '@/lib/form';

interface BankAccount {
    id: number;
    name: string;
    /** The bank code of a Dutch IBAN, for the bank's logo. */
    bankCode: string | null;
    iban: string;
    open: number;
    figures: {
        statement: string;
        bank: number;
        ledger: number;
        difference: number;
        gap: boolean;
        ponto: boolean;
    } | null;
}

interface Props {
    canBook: boolean;
    /** The recurring bookings whose date has come, for the penningmeester to book or skip. */
    due: Recurring[];
    /** The days of Mollie payments that wait for their proposal. */
    mollie: MollieDay[];
    settlements: MollieSettlement[];
    /** Mollie's invoices whose btw waits to be deducted. */
    mollieInvoices: MollieInvoice[];
    /** The Mollie movements OpenCash does not book, until marked handled. */
    mollieRefused: MollieRefusedMovement[];
    /** Who turned automatic booking on, while it stands still because they lost the role. */
    automaticStill: string | null;
    accounts: BankAccount[];
    lines: BankLine[];
    parked: number;
    ledgerAccounts: LedgerAccount[];
    kostenplaatsen: Numbered[];
    subkostenplaatsen: Subkostenplaatsen;
    relaties: Numbered[];
    assetSettings: AssetSettings;
    /** The Congressus sale invoices that wait for a booking, a write-off or Overslaan. */
    invoices: InvoiceProposal[];
    receivables: Receivables | null;
    /** The bank's consent for Ponto or a stopped read, for whoever may act on Ponto. */
    pontoConsent: PontoConsent | null;
    /** The booked lines the bank changed afterwards, until the penningmeester marks them seen. */
    changedByBank: ChangedLine[];
    /** The lines in another currency than the euro, which wait for a booking in euro. */
    foreignLines: ForeignLine[];
}

/** A part of a bank line the bank changed after it was booked. */
type ChangedPart =
    | { part: 'date'; old: string; new: string }
    | { part: 'amount'; old: number; new: number }
    | { part: 'counterparty'; old: string | null; new: string | null }
    | { part: 'description'; old: string; new: string };

interface ChangedLine {
    id: number;
    account: string | null;
    date: string;
    counterparty: string | null;
    description: string;
    cents: number;
    /** Each part the bank changed, as the line has it and as the bank now gives it. */
    changes: ChangedPart[];
    /** The entry the line got. */
    entry: number;
}

const TE_VERWERKEN = '/te-verwerken';

// The imported bank lines that wait for a booking, under each bank account's bank and ledger
// balance (docs/ARCHITECTURE.md 6). Only the penningmeester uploads and books.
export default function TeVerwerken({
    canBook,
    due,
    accounts,
    lines,
    parked,
    mollie,
    settlements,
    mollieInvoices,
    mollieRefused,
    automaticStill,
    invoices,
    receivables,
    pontoConsent,
    changedByBank,
    foreignLines,
    ...choices
}: Props) {
    const t = useMessages();
    const v = t.teVerwerken;
    const format = useFormat();
    const decisions = useDecisions();
    const { errors } = usePage().props;
    const refused = errors.line ?? errors.invoices;
    const skipped = usePage().flash.pontoSkipped as { lines: number; from: string } | undefined;

    return (
        <Page
            title={t.navigation.teVerwerken}
            crumbs={[{ label: t.navigation.boekingen, href: '/boekingen' }]}
            action={canBook && accounts.length > 0 && <Upload />}
        >
            <PontoConsentBanner consent={pontoConsent} />
            {skipped && (
                <Alert>
                    <TriangleAlertIcon />
                    <AlertDescription>{v.pontoSkipped(skipped.lines, format.date(skipped.from))}</AlertDescription>
                </Alert>
            )}
            {parked !== 0 && (
                <Alert>
                    <TriangleAlertIcon />
                    <AlertDescription>{v.parked(format.money(parked))}</AlertDescription>
                </Alert>
            )}
            {automaticStill && (
                <Alert>
                    <TriangleAlertIcon />
                    <AlertDescription>{t.koppelingen.automaticStill(automaticStill)}</AlertDescription>
                </Alert>
            )}
            {changedByBank.length > 0 && <ChangedByBank lines={changedByBank} canBook={canBook} />}
            {foreignLines.length > 0 && <ForeignLines lines={foreignLines} canBook={canBook} {...choices} />}
            {due.length > 0 && <Due due={due} />}
            {mollie.length > 0 && <MollieDays days={mollie} canBook={canBook} {...choices} />}
            {invoices.length > 0 && (
                <CongressusInvoices invoices={invoices} receivables={receivables} canBook={canBook} {...choices} />
            )}
            {settlements.length > 0 && <MollieSettlements settlements={settlements} canBook={canBook} {...choices} />}
            {mollieInvoices.length > 0 && <MollieInvoices invoices={mollieInvoices} canBook={canBook} {...choices} />}
            {mollieRefused.length > 0 && <MollieRefused movements={mollieRefused} canBook={canBook} />}
            {accounts.length === 0 ? (
                <p className="text-sm text-muted-foreground">{v.noAccounts}</p>
            ) : (
                <div className="grid gap-4 lg:grid-cols-2">
                    {accounts.map((account) => (
                        <Card key={account.id}>
                            <CardHeader>
                                <CardTitle className="flex items-center gap-2">
                                    <BankLogo code={account.bankCode} />
                                    {account.name}
                                </CardTitle>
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
                                            {(account.figures.ponto ? v.pontoBalance : v.statement)(
                                                format.date(account.figures.statement),
                                            )}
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
            {refused && (
                <Alert variant="destructive" role="alert">
                    <TriangleAlertIcon />
                    <AlertDescription>{validationMessage(t, refused)}</AlertDescription>
                </Alert>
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
                                            {line.possibleDuplicate && <PossibleDuplicate />}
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
                                            {line.congressus ? (
                                                <Collection collection={line.congressus} />
                                            ) : line.recurring ? (
                                                <div className="flex items-center gap-1">
                                                    <RepeatIcon className="size-4" aria-hidden />
                                                    {line.recurring.description}
                                                </div>
                                            ) : proposed ? (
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
                                                        ...(line.congressus?.difference === 0
                                                            ? [
                                                                  {
                                                                      label: line.congressus.storno
                                                                          ? v.bookStorno
                                                                          : v.bookCollection,
                                                                      icon: LandmarkIcon,
                                                                      onSelect: () =>
                                                                          router.post(
                                                                              `${TE_VERWERKEN}/${line.id}/incasso`,
                                                                              {},
                                                                              { preserveScroll: true },
                                                                          ),
                                                                  },
                                                              ]
                                                            : []),
                                                        ...(line.recurring
                                                            ? [
                                                                  {
                                                                      label: t.recurring.bookAs(
                                                                          line.recurring.description ?? '',
                                                                      ),
                                                                      icon: RepeatIcon,
                                                                      onSelect: () => confirm(line),
                                                                  },
                                                              ]
                                                            : []),
                                                        {
                                                            label: v.book,
                                                            icon: NotebookPenIcon,
                                                            dialog: (dialog) => (
                                                                <BankLineDialog
                                                                    title={v.bookTitle(who)}
                                                                    submit={v.book}
                                                                    line={line}
                                                                    {...choices}
                                                                    {...dialog}
                                                                />
                                                            ),
                                                        },
                                                        ...(line.possibleDuplicate ? decisions(line.id) : []),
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

/** Keeps a possible duplicate as a line of its own, or confirms it, which takes it off the list. */
function useDecisions(): (line: number) => RowAction[] {
    const v = useMessages().teVerwerken;
    const decide = (line: number, decision: 'confirmed' | 'kept') =>
        router.post(`${TE_VERWERKEN}/${line}/dubbel`, { decision }, { preserveScroll: true });

    return (line) => [
        { label: v.keepBoth, icon: CopyCheckIcon, onSelect: () => decide(line, 'kept') },
        { label: v.confirmDuplicate, icon: CopyXIcon, destructive: true, onSelect: () => decide(line, 'confirmed') },
    ];
}

/** Books a bank line as the due recurring booking it pays, with that booking's lines. */
function confirm(line: BankLine) {
    if (!line.recurring) return;
    router.post(
        `${TE_VERWERKEN}/${line.id}/boeking`,
        { recurring: line.recurring.id, description: line.recurring.description ?? '' },
        { preserveScroll: true },
    );
}

/** The recurring bookings whose date has come: each is booked through the booking form or skipped. */
function Due({ due }: { due: Recurring[] }) {
    const t = useMessages();
    const r = t.recurring;
    const format = useFormat();

    return (
        <Card>
            <CardHeader>
                <CardTitle>
                    <h2>{r.due}</h2>
                </CardTitle>
            </CardHeader>
            <CardContent>
                <ul className="divide-y">
                    {due.map((item) => {
                        const name = item.description ?? t.newBooking.kinds[item.kind];
                        return (
                            <li key={item.id} className="flex flex-wrap items-center gap-x-4 gap-y-2 py-3">
                                <div className="min-w-0 flex-1">
                                    <div className="font-medium">{name}</div>
                                    <div className="text-sm text-muted-foreground tabular-nums">
                                        {format.date(item.next)}
                                        {item.cents !== null && ` · ${format.money(item.cents)}`}
                                    </div>
                                </div>
                                <div className="flex gap-2">
                                    <Button
                                        variant="outline"
                                        size="sm"
                                        aria-label={`${r.skip}: ${name}`}
                                        onClick={() =>
                                            router.post(
                                                `/boekingen/terugkerend/${item.id}/overslaan`,
                                                {},
                                                { preserveScroll: true },
                                            )
                                        }
                                    >
                                        <SkipForwardIcon data-icon="inline-start" />
                                        {r.skip}
                                    </Button>
                                    <Link
                                        href={`/boekingen/nieuw?recurring=${item.id}`}
                                        aria-label={`${t.teVerwerken.book}: ${name}`}
                                        className={buttonVariants({ size: 'sm' })}
                                    >
                                        <NotebookPenIcon data-icon="inline-start" />
                                        {t.teVerwerken.book}
                                    </Link>
                                </div>
                            </li>
                        );
                    })}
                </ul>
            </CardContent>
        </Card>
    );
}

/** The booked lines the bank changed afterwards: each keeps its values and links to its entry. */
function ChangedByBank({ lines, canBook }: { lines: ChangedLine[]; canBook: boolean }) {
    const t = useMessages();
    const v = t.teVerwerken;
    const format = useFormat();

    return (
        <Card>
            <CardHeader>
                <CardTitle>
                    <h2>{v.changedByBank}</h2>
                </CardTitle>
            </CardHeader>
            <CardContent>
                <ul className="divide-y">
                    {lines.map((line) => {
                        const name = line.counterparty ?? line.description;
                        return (
                            <li key={line.id} className="flex flex-wrap items-center gap-x-4 gap-y-2 py-3">
                                <div className="min-w-0 flex-1 basis-64">
                                    <div className="truncate font-medium">{name}</div>
                                    <div className="text-sm text-muted-foreground tabular-nums">
                                        {format.date(line.date)} ·{' '}
                                        <span className="whitespace-nowrap">{format.money(line.cents)}</span>
                                    </div>
                                    <p className="mt-1 text-sm">{v.bankChanged}</p>
                                    <ul className="text-sm">
                                        {line.changes.map((change) => {
                                            const shown = (value: ChangedPart['old']) =>
                                                change.part === 'date'
                                                    ? format.date(value as string)
                                                    : change.part === 'amount'
                                                      ? format.money(value as number)
                                                      : ((value as string | null) ?? v.none);
                                            return (
                                                <li key={change.part} className="break-words">
                                                    {v.bankChanges[change.part]}: {shown(change.old)}{' '}
                                                    <span aria-hidden="true">→</span>
                                                    <span className="sr-only">{v.becomes}</span>{' '}
                                                    <span className="font-medium">{shown(change.new)}</span>
                                                </li>
                                            );
                                        })}
                                    </ul>
                                </div>
                                <div className="flex gap-2">
                                    <Link
                                        href={`/boekingen/${line.entry}`}
                                        aria-label={`${v.entry}: ${name}`}
                                        className={buttonVariants({ variant: 'outline', size: 'sm' })}
                                    >
                                        {v.entry}
                                    </Link>
                                    {canBook && (
                                        <Button
                                            size="sm"
                                            aria-label={`${v.seen}: ${name}`}
                                            onClick={() =>
                                                router.post(
                                                    `${TE_VERWERKEN}/${line.id}/bankwijziging`,
                                                    {},
                                                    { preserveScroll: true },
                                                )
                                            }
                                        >
                                            <CheckIcon data-icon="inline-start" />
                                            {v.seen}
                                        </Button>
                                    )}
                                </div>
                            </li>
                        );
                    })}
                </ul>
            </CardContent>
        </Card>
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
            disabled={form.processing}
            onSubmit={() => form.post(TE_VERWERKEN, { onSuccess: () => setOpen(false) })}
        >
            <Field data-invalid={form.errors.file ? true : undefined}>
                <FieldLabel htmlFor="statement">{t.common.file}</FieldLabel>
                <Input
                    id="statement"
                    type="file"
                    accept=".xml,.zip,application/xml,text/xml,application/zip"
                    required
                    aria-invalid={form.errors.file ? true : undefined}
                    onChange={(event) => form.setData('file', event.currentTarget.files?.[0] ?? null)}
                />
                <FieldError>{form.errors.file && validationMessage(t, form.errors.file)}</FieldError>
            </Field>
        </FormDialog>
    );
}
