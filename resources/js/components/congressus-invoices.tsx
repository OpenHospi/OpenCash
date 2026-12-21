// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router, usePage } from '@inertiajs/react';
import { NotebookPenIcon, SkipForwardIcon, TriangleAlertIcon } from 'lucide-react';
import { useState } from 'react';

import { AccountSearch } from '@/components/AccountSearch';
import type { BankChoices } from '@/components/bank-line-dialog';
import { FormDialog } from '@/components/form-dialog';
import { NumberedSelect } from '@/components/numbered-select';
import { SubkostenplaatsSelect } from '@/components/subkostenplaats-select';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useFormat, useMessages, validationMessage } from '@/lang';
import { useForm } from '@/lib/form';

/** The part of an invoice proposal at one btw percentage, as the server computes it in cents. */
interface Rate {
    /** The btw percentage, the key the form sends the account under. */
    percentage: number;
    btw: number;
    revenue: number;
    /** The remembered or default revenue account; null waits for the penningmeester. */
    account: number | null;
}

/** A Congressus sale invoice that waits in Te verwerken. */
export interface InvoiceProposal {
    id: number;
    congressusId: number;
    number: string | null;
    addressee: string | null;
    status: string;
    date: string | null;
    receivable: number;
    receivableAccount: number | null;
    rates: Rate[];
    /** Why the invoice cannot be booked as it is, as a validation message key. */
    blocked: string | null;
    /** What a booked uncollectible invoice still has open, to write off. */
    writeOff: number | null;
}

/** The receivables in the ledger beside what Congressus has open, in cents. */
export interface Receivables {
    ledger: number;
    congressus: number;
}

const BLOCKED: Record<string, string> = {
    noDate: 'congressusNoDate',
    noItems: 'congressusNoItems',
    pricesDisagree: 'congressusPricesDisagree',
    negativeRate: 'congressusUnknownRate',
    unknownRate: 'congressusUnknownRate',
    tooLarge: 'amount',
    notBtwPlichtig: 'congressusNotBtwPlichtig',
    noReceivableAccount: 'congressusNoReceivableAccount',
    noBtwAccount: 'btwAccount',
};

/** Formats a btw percentage in the page's language. */
function usePercent() {
    const { locale } = usePage().props;
    const number = new Intl.NumberFormat(locale, { maximumFractionDigits: 4 });
    return (value: number) => `${number.format(value)}%`;
}

/**
 * The Congressus sale invoices in Te verwerken (docs/ARCHITECTURE.md 4.4): each is a proposal the
 * penningmeester books, writes off when uncollectible, or skips, one or several at once.
 */
export function CongressusInvoices({
    invoices,
    receivables,
    canBook,
    ...choices
}: BankChoices & { invoices: InvoiceProposal[]; receivables: Receivables | null; canBook: boolean }) {
    const t = useMessages();
    const v = t.teVerwerken;
    const format = useFormat();
    const [selected, setSelected] = useState<number[]>([]);
    const name = (invoice: InvoiceProposal) => invoice.number ?? String(invoice.congressusId);
    const skippable = invoices.filter((invoice) => invoice.writeOff === null);

    return (
        <section aria-labelledby="congressus-invoices" className="flex flex-col gap-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
                <h2 id="congressus-invoices" className="flex items-center gap-2 font-semibold">
                    {v.invoices}
                    <Badge variant="secondary">{invoices.length}</Badge>
                </h2>
                {canBook && selected.length > 0 && (
                    <Button
                        variant="outline"
                        size="sm"
                        onClick={() =>
                            router.post(
                                '/te-verwerken/congressus/overslaan',
                                { invoices: selected },
                                { preserveScroll: true, onSuccess: () => setSelected([]) },
                            )
                        }
                    >
                        <SkipForwardIcon data-icon="inline-start" />
                        {v.skipSelected(selected.length)}
                    </Button>
                )}
            </div>
            {receivables && receivables.ledger !== receivables.congressus && (
                <Alert>
                    <TriangleAlertIcon />
                    <AlertDescription>
                        {v.receivables(format.money(receivables.ledger), format.money(receivables.congressus))}
                    </AlertDescription>
                </Alert>
            )}
            <div className="overflow-x-auto rounded-lg border">
                <Table>
                    <TableCaption className="sr-only">{v.invoicesCaption}</TableCaption>
                    <TableHeader className="bg-muted">
                        <TableRow>
                            {canBook && (
                                <TableHead scope="col">
                                    <span className="sr-only">{v.skip}</span>
                                </TableHead>
                            )}
                            <TableHead scope="col">{v.invoice}</TableHead>
                            <TableHead scope="col" className="hidden sm:table-cell">
                                {t.common.date}
                            </TableHead>
                            <TableHead scope="col" className="text-right">
                                {v.amount}
                            </TableHead>
                            {canBook && (
                                <TableHead scope="col">
                                    <span className="sr-only">{t.common.actions}</span>
                                </TableHead>
                            )}
                        </TableRow>
                    </TableHeader>
                    <TableBody>
                        {invoices.map((invoice) => (
                            <TableRow key={invoice.id}>
                                {canBook && (
                                    <TableCell>
                                        {skippable.includes(invoice) && (
                                            <Checkbox
                                                aria-label={v.select(name(invoice))}
                                                checked={selected.includes(invoice.id)}
                                                onCheckedChange={(checked) =>
                                                    setSelected((now) =>
                                                        checked === true
                                                            ? [...now, invoice.id]
                                                            : now.filter((id) => id !== invoice.id),
                                                    )
                                                }
                                            />
                                        )}
                                    </TableCell>
                                )}
                                <TableCell className="whitespace-normal">
                                    <div className="font-medium">{name(invoice)}</div>
                                    {invoice.addressee && (
                                        <div className="text-muted-foreground">{invoice.addressee}</div>
                                    )}
                                    {invoice.receivable < 0 && <Badge variant="outline">{v.credit}</Badge>}
                                    {invoice.status === 'uncollectible' && (
                                        <Badge variant="outline">{v.uncollectible}</Badge>
                                    )}
                                    {invoice.blocked && (
                                        <p className="mt-1 flex items-center gap-1 text-sm">
                                            <TriangleAlertIcon className="size-4 shrink-0" aria-hidden />
                                            {validationMessage(t, BLOCKED[invoice.blocked] ?? invoice.blocked)}
                                        </p>
                                    )}
                                </TableCell>
                                <TableCell className="hidden tabular-nums sm:table-cell">
                                    {invoice.date && format.date(invoice.date)}
                                </TableCell>
                                <TableCell className="text-right tabular-nums">
                                    {format.money(invoice.writeOff ?? invoice.receivable)}
                                </TableCell>
                                {canBook && (
                                    <TableCell className="text-right">
                                        {invoice.writeOff !== null ? (
                                            <WriteOffDialog invoice={invoice} name={name(invoice)} {...choices} />
                                        ) : (
                                            !invoice.blocked && (
                                                <BookDialog invoice={invoice} name={name(invoice)} {...choices} />
                                            )
                                        )}
                                    </TableCell>
                                )}
                            </TableRow>
                        ))}
                    </TableBody>
                </Table>
            </div>
        </section>
    );
}

type DialogProps = BankChoices & { invoice: InvoiceProposal; name: string };

/** Books an invoice as proposed: a revenue account per btw percentage, the kostenplaats, Onthouden. */
function BookDialog({ invoice, name, ledgerAccounts, kostenplaatsen, subkostenplaatsen }: DialogProps) {
    const t = useMessages();
    const v = t.teVerwerken;
    const format = useFormat();
    const percent = usePercent();
    const [open, setOpen] = useState(false);
    const form = useForm({
        accounts: invoice.rates.map((rate) => ({
            percentage: String(rate.percentage),
            account: rate.account === null ? '' : String(rate.account),
        })),
        kostenplaats: '',
        subkostenplaats: '',
        remember: false,
    });
    const errors: Partial<Record<string, string>> = form.errors;
    const error = (field: string) => {
        const key = errors[field];
        return key && validationMessage(t, key);
    };
    const general = Object.entries(errors).find(([field]) => !['accounts', 'kostenplaats'].includes(field))?.[1];
    const receivable = ledgerAccounts.find((account) => account.value === invoice.receivableAccount);

    return (
        <FormDialog
            open={open}
            onOpenChange={(next) => {
                setOpen(next);
                if (!next) form.reset();
            }}
            trigger={
                <Button size="sm" aria-label={`${v.book}: ${name}`}>
                    <NotebookPenIcon data-icon="inline-start" />
                    {v.book}
                </Button>
            }
            title={v.bookTitle(name)}
            submit={v.book}
            onSubmit={() =>
                form.post(`/te-verwerken/congressus/${invoice.id}/boeking`, {
                    preserveScroll: true,
                    onSuccess: () => setOpen(false),
                })
            }
        >
            <dl className="grid grid-cols-[1fr_auto] gap-x-4 gap-y-1 text-sm">
                <dt className="text-muted-foreground">
                    {v.receivable}
                    {receivable && ` · ${receivable.number} ${receivable.name}`}
                </dt>
                <dd className="text-right tabular-nums">{format.money(invoice.receivable)}</dd>
                {invoice.rates.map((rate) => (
                    <div key={rate.percentage} className="contents">
                        <dt className="text-muted-foreground">{v.revenue(percent(rate.percentage))}</dt>
                        <dd className="text-right tabular-nums">{format.money(rate.revenue)}</dd>
                        {rate.btw !== 0 && (
                            <>
                                <dt className="text-muted-foreground">{v.btw(percent(rate.percentage))}</dt>
                                <dd className="text-right tabular-nums">{format.money(rate.btw)}</dd>
                            </>
                        )}
                    </div>
                ))}
            </dl>
            {invoice.rates.map((rate, index) => (
                <AccountSearch
                    key={rate.percentage}
                    name={`accounts.${index}.account`}
                    label={v.revenue(percent(rate.percentage))}
                    accounts={ledgerAccounts}
                    defaultNumber={ledgerAccounts.find((account) => account.value === rate.account)?.number}
                    error={index === 0 ? error('accounts') || undefined : undefined}
                    onAccount={(account) =>
                        form.setData(
                            'accounts',
                            form.data.accounts.map((choice, at) =>
                                at === index ? { ...choice, account: account ? String(account.value) : '' } : choice,
                            ),
                        )
                    }
                />
            ))}
            <NumberedSelect
                id={`invoice-kostenplaats-${invoice.id}`}
                name="kostenplaats"
                label={t.common.kostenplaats}
                items={kostenplaatsen}
                optional
                onValue={(value) => form.setData((data) => ({ ...data, kostenplaats: value, subkostenplaats: '' }))}
            />
            {subkostenplaatsen && form.data.kostenplaats && (
                <SubkostenplaatsSelect
                    key={form.data.kostenplaats}
                    id={`invoice-subkostenplaats-${invoice.id}`}
                    name="subkostenplaats"
                    kostenplaats={form.data.kostenplaats}
                    subkostenplaatsen={subkostenplaatsen}
                    defaultValue={form.data.subkostenplaats}
                    onValue={(value) => form.setData('subkostenplaats', value)}
                />
            )}
            <Field orientation="horizontal">
                <Checkbox
                    id={`invoice-remember-${invoice.id}`}
                    checked={form.data.remember}
                    onCheckedChange={(checked) => form.setData('remember', checked === true)}
                />
                <FieldLabel htmlFor={`invoice-remember-${invoice.id}`} className="font-normal">
                    {v.remember}
                </FieldLabel>
            </Field>
            {general && <FieldError>{validationMessage(t, general)}</FieldError>}
        </FormDialog>
    );
}

/** Writes off what an uncollectible invoice still has open, today, on Oninbare contributie. */
function WriteOffDialog({ invoice, name, kostenplaatsen, subkostenplaatsen }: DialogProps) {
    const t = useMessages();
    const v = t.teVerwerken;
    const format = useFormat();
    const [open, setOpen] = useState(false);
    const form = useForm({ kostenplaats: '', subkostenplaats: '' });
    const general = Object.values(form.errors)[0];

    return (
        <FormDialog
            open={open}
            onOpenChange={(next) => {
                setOpen(next);
                if (!next) form.reset();
            }}
            trigger={
                <Button size="sm" variant="outline" aria-label={`${v.writeOff}: ${name}`}>
                    {v.writeOff}
                </Button>
            }
            title={v.writeOffTitle(name)}
            line={v.writeOffLine(format.money(invoice.writeOff ?? 0))}
            submit={v.writeOff}
            onSubmit={() =>
                form.post(`/te-verwerken/congressus/${invoice.id}/afboeking`, {
                    preserveScroll: true,
                    onSuccess: () => setOpen(false),
                })
            }
        >
            <NumberedSelect
                id={`write-off-kostenplaats-${invoice.id}`}
                name="kostenplaats"
                label={t.common.kostenplaats}
                items={kostenplaatsen}
                optional
                onValue={(value) => form.setData((data) => ({ ...data, kostenplaats: value, subkostenplaats: '' }))}
            />
            {subkostenplaatsen && form.data.kostenplaats && (
                <SubkostenplaatsSelect
                    key={form.data.kostenplaats}
                    id={`write-off-subkostenplaats-${invoice.id}`}
                    name="subkostenplaats"
                    kostenplaats={form.data.kostenplaats}
                    subkostenplaatsen={subkostenplaatsen}
                    defaultValue={form.data.subkostenplaats}
                    onValue={(value) => form.setData('subkostenplaats', value)}
                />
            )}
            {general && <FieldError>{validationMessage(t, general)}</FieldError>}
        </FormDialog>
    );
}
