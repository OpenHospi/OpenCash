// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { NotebookPenIcon } from 'lucide-react';
import { useState } from 'react';

import { AccountSearch } from '@/components/AccountSearch';
import type { BankChoices } from '@/components/bank-line-dialog';
import { SimpleSelect } from '@/components/booking-lines';
import { FormDialog } from '@/components/form-dialog';
import { NumberedSelect } from '@/components/numbered-select';
import { SubkostenplaatsSelect } from '@/components/subkostenplaats-select';
import { Accordion, AccordionContent, AccordionItem, AccordionTrigger } from '@/components/ui/accordion';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox } from '@/components/ui/checkbox';
import { Field, FieldError, FieldLabel, FieldSet, FieldLegend } from '@/components/ui/field';
import { useFormat, useMessages, validationMessage } from '@/lang';
import { useForm } from '@/lib/form';

type Btw = 'hoog' | 'laag';

/** How a movement books: the account, its kostenplaats and the btw tariff the amount includes. */
interface Coding {
    account: number;
    kostenplaats: number | null;
    subkostenplaats: number | null;
    btw: Btw | null;
}

/** A payment, refund or chargeback of a day, with the coding OpenCash proposes. */
interface MollieRow {
    id: number;
    kind: string;
    cents: number;
    description: string | null;
    coding: Coding | null;
    origin: 'rule' | 'last' | 'original' | 'congressus' | null;
    /** A refund or chargeback of a booked payment, which takes that payment's coding. */
    fixed: boolean;
}

/** A day whose Mollie movements wait for the proposal. */
export interface MollieDay {
    on: string;
    count: number;
    cents: number;
    /** The percent of each btw tariff on the day, or null while the vereniging is not btw-plichtig then. */
    tarieven: { hoog: number | null; laag: number | null } | null;
    rows: MollieRow[];
}

/**
 * The days of Mollie payments that wait in Te verwerken, each with its movements and their proposed
 * coding; the penningmeester books a day as one entry (docs/ARCHITECTURE.md 5.1).
 */
export function MollieDays({ days, canBook, ...choices }: { days: MollieDay[]; canBook: boolean } & BankChoices) {
    const t = useMessages();
    const v = t.teVerwerken;
    const format = useFormat();
    const account = (id: number | undefined) => choices.ledgerAccounts.find((item) => item.value === id);

    return (
        <Card>
            <CardHeader>
                <CardTitle>
                    <h2>{v.mollie}</h2>
                </CardTitle>
            </CardHeader>
            <CardContent>
                <Accordion className="w-full">
                    {days.map((day) => (
                        <AccordionItem key={day.on} value={day.on}>
                            <AccordionTrigger>
                                <span className="flex flex-1 flex-wrap justify-between gap-x-4 tabular-nums">
                                    <span>
                                        {format.date(day.on)} · {v.mollieCount(day.count)}
                                    </span>
                                    <span>{format.money(day.cents)}</span>
                                </span>
                            </AccordionTrigger>
                            <AccordionContent>
                                <ul className="divide-y">
                                    {day.rows.map((row) => {
                                        const proposed = account(row.coding?.account);
                                        return (
                                            <li key={row.id} className="flex flex-wrap gap-x-4 gap-y-1 py-2 text-sm">
                                                <div className="min-w-0 flex-1">
                                                    <div className="font-medium">
                                                        {row.description ?? v.mollieKinds[row.kind] ?? row.kind}
                                                    </div>
                                                    <div className="text-muted-foreground">
                                                        {proposed
                                                            ? `${proposed.number} ${proposed.name}`
                                                            : v.noProposal}
                                                        {row.origin && (
                                                            <Badge variant="outline" className="ml-2">
                                                                {v.mollieOrigins[row.origin]}
                                                            </Badge>
                                                        )}
                                                    </div>
                                                </div>
                                                <div className="tabular-nums">{format.money(row.cents)}</div>
                                            </li>
                                        );
                                    })}
                                </ul>
                                {canBook && <BookDay day={day} {...choices} />}
                            </AccordionContent>
                        </AccordionItem>
                    ))}
                </Accordion>
            </CardContent>
        </Card>
    );
}

interface RowForm {
    transaction: number;
    account: string;
    kostenplaats: string;
    subkostenplaats: string;
    btw: 'geen' | Btw;
    remember: boolean;
}

/** Confirms a day: every row with its coding, changed where the penningmeester changes it. */
function BookDay({ day, ledgerAccounts, kostenplaatsen, subkostenplaatsen }: { day: MollieDay } & BankChoices) {
    const t = useMessages();
    const v = t.teVerwerken;
    const n = t.newBooking;
    const format = useFormat();
    const [open, setOpen] = useState(false);
    const form = useForm<{ rows: RowForm[] }>({
        rows: day.rows.map((row) => ({
            transaction: row.id,
            account: row.coding ? String(row.coding.account) : '',
            kostenplaats: row.coding?.kostenplaats ? String(row.coding.kostenplaats) : '',
            subkostenplaats: row.coding?.subkostenplaats ? String(row.coding.subkostenplaats) : '',
            btw: row.coding?.btw ?? 'geen',
            remember: false,
        })),
    });
    const errors: Partial<Record<string, string>> = form.errors;
    const error = (field: string) => {
        const key = errors[field];
        return key && validationMessage(t, key);
    };
    const set = (index: number, change: Partial<RowForm>) =>
        form.setData(
            'rows',
            form.data.rows.map((row, at) => (at === index ? { ...row, ...change } : row)),
        );
    const btwItems = (['geen', 'hoog', 'laag'] as const)
        .filter((code) => code === 'geen' || day.tarieven?.[code] != null)
        .map((code) => ({ value: code, label: n.btwCodes[code] }));
    const title = v.mollieBook(format.date(day.on));

    return (
        <FormDialog
            open={open}
            onOpenChange={(next) => {
                setOpen(next);
                if (!next) form.reset();
            }}
            trigger={
                <Button size="sm" className="mt-3" aria-label={title}>
                    <NotebookPenIcon data-icon="inline-start" />
                    {v.book}
                </Button>
            }
            title={title}
            line={`${v.mollieCount(day.count)} · ${format.money(day.cents)}`}
            submit={v.mollieConfirm}
            disabled={form.processing}
            onSubmit={() => {
                form.transform((data) => ({
                    rows: data.rows.map((row) => ({
                        transaction: row.transaction,
                        account: row.account ? Number(row.account) : null,
                        kostenplaats: row.kostenplaats ? Number(row.kostenplaats) : null,
                        subkostenplaats: row.subkostenplaats ? Number(row.subkostenplaats) : null,
                        btw: row.btw === 'geen' ? null : row.btw,
                        remember: row.remember,
                    })),
                }));
                form.post(`/te-verwerken/mollie/${day.on}`, {
                    preserveScroll: true,
                    onSuccess: () => setOpen(false),
                });
            }}
        >
            {(error('rows') || error('date')) && <FieldError>{error('rows') || error('date')}</FieldError>}
            {day.rows.map((row, index) => {
                const data = form.data.rows[index];
                const chosen = ledgerAccounts.find((item) => String(item.value) === data.account);
                const result = chosen?.kind === 'baten' || chosen?.kind === 'lasten';
                const name = row.description ?? v.mollieKinds[row.kind] ?? row.kind;
                const field = (rest: string) => error(`rows.${index}.${rest}`);
                return (
                    <FieldSet key={row.id} className="rounded-lg border p-3">
                        <FieldLegend variant="label" className="flex w-full justify-between gap-2">
                            <span>{name}</span>
                            <span className="tabular-nums">{format.money(row.cents)}</span>
                        </FieldLegend>
                        {row.fixed ? (
                            <p className="text-sm text-muted-foreground">
                                {row.origin === 'congressus' ? v.mollieCongressusFixed : v.mollieFixed}:{' '}
                                {chosen ? `${chosen.number} ${chosen.name}` : ''}
                            </p>
                        ) : (
                            <>
                                <AccountSearch
                                    name={`rows.${index}.account`}
                                    label={v.account}
                                    accounts={ledgerAccounts}
                                    defaultNumber={chosen?.number}
                                    error={field('account') || undefined}
                                    onAccount={(account) =>
                                        set(index, {
                                            account: account ? String(account.value) : '',
                                            kostenplaats: '',
                                            subkostenplaats: '',
                                            btw: 'geen',
                                        })
                                    }
                                />
                                {result && (
                                    <NumberedSelect
                                        key={`kp-${data.account}`}
                                        id={`mollie-kostenplaats-${row.id}`}
                                        name={`rows.${index}.kostenplaats`}
                                        label={t.common.kostenplaats}
                                        items={kostenplaatsen}
                                        defaultValue={data.kostenplaats}
                                        optional
                                        onValue={(value) => set(index, { kostenplaats: value, subkostenplaats: '' })}
                                    />
                                )}
                                {result && subkostenplaatsen && data.kostenplaats && (
                                    <SubkostenplaatsSelect
                                        key={data.kostenplaats}
                                        id={`mollie-subkostenplaats-${row.id}`}
                                        name={`rows.${index}.subkostenplaats`}
                                        kostenplaats={data.kostenplaats}
                                        subkostenplaatsen={subkostenplaatsen}
                                        defaultValue={data.subkostenplaats}
                                        onValue={(value) => set(index, { subkostenplaats: value })}
                                    />
                                )}
                                {result && day.tarieven && (
                                    <SimpleSelect
                                        key={`btw-${data.account}`}
                                        id={`mollie-btw-${row.id}`}
                                        label={n.btw}
                                        items={btwItems}
                                        defaultValue={data.btw}
                                        error={field('btw')}
                                        onValue={(code) => set(index, { btw: code as RowForm['btw'] })}
                                    />
                                )}
                                {row.kind === 'payment' && (
                                    <Field orientation="horizontal">
                                        <Checkbox
                                            id={`mollie-remember-${row.id}`}
                                            checked={data.remember}
                                            onCheckedChange={(checked) => set(index, { remember: checked === true })}
                                        />
                                        <FieldLabel htmlFor={`mollie-remember-${row.id}`} className="font-normal">
                                            {v.mollieRemember}
                                        </FieldLabel>
                                    </Field>
                                )}
                            </>
                        )}
                    </FieldSet>
                );
            })}
        </FormDialog>
    );
}
