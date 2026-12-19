// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { useForm } from '@inertiajs/react';
import { NotebookPenIcon } from 'lucide-react';
import { useState } from 'react';

import { AccountSearch } from '@/components/AccountSearch';
import type { BankChoices } from '@/components/bank-line-dialog';
import { FormDialog } from '@/components/form-dialog';
import { NumberedSelect } from '@/components/numbered-select';
import { SubkostenplaatsSelect } from '@/components/subkostenplaats-select';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { FieldError } from '@/components/ui/field';
import { useFormat, useMessages, validationMessage } from '@/lang';

/** A settlement Mollie paid out whose costs wait, with the cost account OpenCash proposes. */
export interface MollieSettlement {
    id: number;
    on: string;
    /** What Mollie paid out to the bank. */
    amount: number;
    revenue: number;
    /** What Mollie withheld: the revenue less what it paid out. */
    costs: number;
    account: number | null;
    kostenplaats: number | null;
    subkostenplaats: number | null;
}

/**
 * The settlements whose costs wait in Te verwerken; the penningmeester books each settlement's
 * costs against the Mollie-saldo (docs/ARCHITECTURE.md 5.1).
 */
export function MollieSettlements({
    settlements,
    canBook,
    ...choices
}: { settlements: MollieSettlement[]; canBook: boolean } & BankChoices) {
    const v = useMessages().teVerwerken;
    const format = useFormat();

    return (
        <Card>
            <CardHeader>
                <CardTitle>
                    <h2>{v.settlements}</h2>
                </CardTitle>
            </CardHeader>
            <CardContent>
                <ul className="divide-y">
                    {settlements.map((settlement) => (
                        <li key={settlement.id} className="flex flex-wrap items-center gap-x-4 gap-y-2 py-2 text-sm">
                            <div className="min-w-0 flex-1">
                                <div className="font-medium">{v.settlementOn(format.date(settlement.on))}</div>
                                <div className="text-muted-foreground tabular-nums">
                                    {v.settlementFigures(
                                        format.money(settlement.revenue),
                                        format.money(settlement.costs),
                                        format.money(settlement.amount),
                                    )}
                                </div>
                            </div>
                            {canBook && (
                                <BookCosts
                                    coding={settlement}
                                    url={`/te-verwerken/mollie-uitbetalingen/${settlement.id}`}
                                    title={v.settlementBook(format.date(settlement.on))}
                                    line={`${v.settlementCosts}: ${format.money(settlement.costs)}`}
                                    submit={v.settlementConfirm}
                                    {...choices}
                                />
                            )}
                        </li>
                    ))}
                </ul>
            </CardContent>
        </Card>
    );
}

/** The cost account, kostenplaats and subkostenplaats OpenCash proposes for Mollie's costs. */
export interface CostCoding {
    account: number | null;
    kostenplaats: number | null;
    subkostenplaats: number | null;
}

/** Books Mollie's costs, or the btw on them, on the cost account the penningmeester confirms. */
export function BookCosts({
    coding,
    url,
    title,
    line,
    submit,
    ledgerAccounts,
    kostenplaatsen,
    subkostenplaatsen,
}: { coding: CostCoding; url: string; title: string; line: string; submit: string } & BankChoices) {
    const t = useMessages();
    const v = t.teVerwerken;
    const [open, setOpen] = useState(false);
    const form = useForm({
        account: coding.account ? String(coding.account) : '',
        kostenplaats: coding.kostenplaats ? String(coding.kostenplaats) : '',
        subkostenplaats: coding.subkostenplaats ? String(coding.subkostenplaats) : '',
    });
    const error = (field: 'account' | 'kostenplaats' | 'subkostenplaats') => {
        const key = form.errors[field];
        return key && validationMessage(t, key);
    };
    const chosen = ledgerAccounts.find((item) => String(item.value) === form.data.account);

    return (
        <FormDialog
            open={open}
            onOpenChange={(next) => {
                setOpen(next);
                if (!next) form.reset();
            }}
            trigger={
                <Button size="sm" aria-label={title}>
                    <NotebookPenIcon data-icon="inline-start" />
                    {v.book}
                </Button>
            }
            title={title}
            line={line}
            submit={submit}
            disabled={form.processing}
            onSubmit={() => {
                form.transform((data) => ({
                    account: data.account ? Number(data.account) : null,
                    kostenplaats: data.kostenplaats ? Number(data.kostenplaats) : null,
                    subkostenplaats: data.subkostenplaats ? Number(data.subkostenplaats) : null,
                }));
                form.post(url, {
                    preserveScroll: true,
                    onSuccess: () => setOpen(false),
                });
            }}
        >
            {error('account') && !chosen && <FieldError>{error('account')}</FieldError>}
            <AccountSearch
                name="account"
                label={v.account}
                accounts={ledgerAccounts}
                defaultNumber={chosen?.number}
                error={(chosen && error('account')) || undefined}
                onAccount={(account) =>
                    form.setData({
                        account: account ? String(account.value) : '',
                        kostenplaats: '',
                        subkostenplaats: '',
                    })
                }
            />
            <NumberedSelect
                key={`kp-${form.data.account}`}
                id="settlement-kostenplaats"
                name="kostenplaats"
                label={t.common.kostenplaats}
                items={kostenplaatsen}
                defaultValue={form.data.kostenplaats}
                optional
                onValue={(value) => form.setData({ ...form.data, kostenplaats: value, subkostenplaats: '' })}
            />
            {subkostenplaatsen && form.data.kostenplaats && (
                <SubkostenplaatsSelect
                    key={form.data.kostenplaats}
                    id="settlement-subkostenplaats"
                    name="subkostenplaats"
                    kostenplaats={form.data.kostenplaats}
                    subkostenplaatsen={subkostenplaatsen}
                    defaultValue={form.data.subkostenplaats}
                    onValue={(value) => form.setData('subkostenplaats', value)}
                />
            )}
        </FormDialog>
    );
}
