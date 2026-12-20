// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { NotebookPenIcon } from 'lucide-react';
import { useState } from 'react';

import { AccountSearch } from '@/components/AccountSearch';
import { AmountInput } from '@/components/AmountInput';
import type { BankChoices } from '@/components/bank-line-dialog';
import { FormDialog } from '@/components/form-dialog';
import { NumberedSelect } from '@/components/numbered-select';
import { SubkostenplaatsSelect } from '@/components/subkostenplaats-select';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { useFormat, useMessages, validationMessage } from '@/lang';
import { useForm } from '@/lib/form';

/** A line read through Ponto in another currency than the euro, which waits for a booking in euro. */
export interface ForeignLine {
    id: number;
    account: string | null;
    date: string;
    counterparty: string | null;
    /** The counterparty's account, an IBAN or another number. */
    iban: string | null;
    description: string;
    /** The ISO 4217 code. */
    currency: string;
    /** The amount in `currency`, credit positive, as an exact decimal. */
    amount: string;
}

/** The lines in another currency, each booked by the penningmeester at the euro amount they enter. */
export function ForeignLines({ lines, canBook, ...choices }: { lines: ForeignLine[]; canBook: boolean } & BankChoices) {
    const t = useMessages();
    const v = t.teVerwerken;
    const format = useFormat();

    return (
        <Card>
            <CardHeader>
                <CardTitle>
                    <h2>{v.foreignLines}</h2>
                </CardTitle>
            </CardHeader>
            <CardContent>
                <ul className="divide-y">
                    {lines.map((line) => {
                        const who = line.counterparty ?? line.iban ?? v.unknownCounterparty;
                        return (
                            <li key={line.id} className="flex flex-wrap items-center gap-x-4 gap-y-2 py-3">
                                <div className="min-w-0 flex-1 basis-64">
                                    <div className="truncate font-medium">{who}</div>
                                    <div className="text-sm text-muted-foreground tabular-nums">
                                        {format.date(line.date)} ·{' '}
                                        <span className="whitespace-nowrap">
                                            {format.currency(line.amount, line.currency)}
                                        </span>
                                    </div>
                                    {line.description && <p className="text-sm break-words">{line.description}</p>}
                                </div>
                                {canBook && <Book line={line} who={who} {...choices} />}
                            </li>
                        );
                    })}
                </ul>
            </CardContent>
        </Card>
    );
}

/** Books a line as a memoriaal against the bank, at the euro amount the penningmeester enters. */
function Book({
    line,
    who,
    ledgerAccounts,
    kostenplaatsen,
    subkostenplaatsen,
}: { line: ForeignLine; who: string } & BankChoices) {
    const t = useMessages();
    const v = t.teVerwerken;
    const format = useFormat();
    const [open, setOpen] = useState(false);
    const form = useForm({
        account: '',
        kostenplaats: '',
        subkostenplaats: '',
        description: [line.counterparty, line.description].filter(Boolean).join(' ').slice(0, 500),
        cents: null as number | null,
    });
    const chosen = ledgerAccounts.find((account) => String(account.value) === form.data.account);
    const result = chosen?.kind === 'baten' || chosen?.kind === 'lasten';
    const errors: Partial<Record<string, string>> = form.errors;
    const error = (field: string) => {
        const key = errors[field] ?? errors[`lines.0.${field}`];
        return key && validationMessage(t, key);
    };

    return (
        <FormDialog
            open={open}
            onOpenChange={setOpen}
            trigger={
                <Button size="sm" aria-label={`${v.book}: ${who}`}>
                    <NotebookPenIcon data-icon="inline-start" />
                    {v.book}
                </Button>
            }
            title={v.bookTitle(who)}
            line={`${format.date(line.date)} · ${format.currency(line.amount, line.currency)}`}
            submit={v.book}
            onSubmit={() => {
                form.transform((data) => ({
                    ...data,
                    account: data.account || null,
                    kostenplaats: result && data.kostenplaats ? data.kostenplaats : null,
                    subkostenplaats: result && data.subkostenplaats ? data.subkostenplaats : null,
                }));
                form.post(`/te-verwerken/valuta/${line.id}/boeking`, {
                    preserveScroll: true,
                    onSuccess: () => setOpen(false),
                });
            }}
        >
            <AccountSearch
                name="account"
                label={v.account}
                accounts={ledgerAccounts}
                error={error('account') || error('date') || undefined}
                onAccount={(account) => form.setData('account', account ? String(account.value) : '')}
            />
            {result && (
                <>
                    <NumberedSelect
                        id={`foreign-kostenplaats-${line.id}`}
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
                            id={`foreign-subkostenplaats-${line.id}`}
                            name="subkostenplaats"
                            kostenplaats={form.data.kostenplaats}
                            subkostenplaatsen={subkostenplaatsen}
                            defaultValue={form.data.subkostenplaats}
                            onValue={(value) => form.setData('subkostenplaats', value)}
                        />
                    )}
                </>
            )}
            <AmountInput
                label={v.euroAmount}
                error={error('cents')}
                onCents={(cents) => form.setData('cents', cents)}
            />
            <Field data-invalid={error('description') ? true : undefined}>
                <FieldLabel htmlFor={`foreign-description-${line.id}`}>{t.common.description}</FieldLabel>
                <Input
                    id={`foreign-description-${line.id}`}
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
