// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, router, usePage } from '@inertiajs/react';
import { CircleAlertIcon, CircleCheckIcon, WalletIcon } from 'lucide-react';
import { useEffect, useState } from 'react';

import { AmountInput } from '@/components/AmountInput';
import { Page } from '@/components/page';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from '@/components/ui/card';
import { Empty, EmptyHeader, EmptyMedia, EmptyTitle } from '@/components/ui/empty';
import { Field, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { Textarea } from '@/components/ui/textarea';
import { useFormat, useMessages, validationMessage } from '@/lang';

/** A kas with its saldo in the books today, in cents. */
export interface CashAccount {
    id: number;
    number: string;
    name: string;
    saldo: number;
}

/** One count: what was counted, the difference with the books and the entry that booked it. */
export interface Count {
    id: number;
    date: string;
    account: string | null;
    counted: number;
    difference: number;
    reason: string | null;
    entry: { id: number; number: string } | null;
}

interface Props {
    canBook: boolean;
    accounts: CashAccount[];
    counts: Count[];
    /** The difference of the count being typed, as the server computes it; null before one is typed. */
    difference: number | null;
}

/** Shows each kas and its counts; whoever books counts a kas and books a difference with a reason. */
export default function Kas({ canBook, accounts, counts, difference }: Props) {
    const t = useMessages();
    const k = t.kas;
    const { date, money, signed } = useFormat();

    return (
        <Page title={t.navigation.kas} crumbs={[{ label: t.navigation.boekingen, href: '/boekingen' }]}>
            {accounts.length === 0 ? (
                <Empty className="border border-dashed">
                    <EmptyHeader>
                        <EmptyMedia variant="icon">
                            <WalletIcon />
                        </EmptyMedia>
                        <EmptyTitle>{k.noKas}</EmptyTitle>
                    </EmptyHeader>
                </Empty>
            ) : (
                <div className="flex flex-col gap-6">
                    {canBook && <CountForm accounts={accounts} difference={difference} />}
                    <section aria-labelledby="kas-history" className="flex min-w-0 flex-col gap-3">
                        <h2 id="kas-history" className="font-medium">
                            {k.history}
                        </h2>
                        {counts.length === 0 ? (
                            <p className="text-muted-foreground">{k.none}</p>
                        ) : (
                            <div className="overflow-x-auto rounded-lg border">
                                <Table>
                                    <TableCaption className="sr-only">{k.history}</TableCaption>
                                    <TableHeader className="bg-muted">
                                        <TableRow>
                                            <TableHead scope="col">{t.common.date}</TableHead>
                                            <TableHead scope="col">{k.account}</TableHead>
                                            <TableHead scope="col" className="text-right">
                                                {k.counted}
                                            </TableHead>
                                            <TableHead scope="col" className="text-right">
                                                {k.difference}
                                            </TableHead>
                                            <TableHead scope="col">{k.reason}</TableHead>
                                            <TableHead scope="col">{k.entry}</TableHead>
                                        </TableRow>
                                    </TableHeader>
                                    <TableBody>
                                        {counts.map((count) => (
                                            <TableRow key={count.id}>
                                                <TableCell className="tabular-nums">{date(count.date)}</TableCell>
                                                <TableCell>{count.account ?? ''}</TableCell>
                                                <TableCell className="text-right tabular-nums">
                                                    {money(count.counted)}
                                                </TableCell>
                                                <TableCell className="text-right whitespace-nowrap tabular-nums">
                                                    {count.difference === 0 ? k.noDifference : signed(count.difference)}
                                                </TableCell>
                                                <TableCell className="whitespace-normal">
                                                    {count.reason ?? ''}
                                                </TableCell>
                                                <TableCell className="tabular-nums">
                                                    {count.entry && (
                                                        <Link
                                                            href={`/boekingen/${count.entry.id}`}
                                                            className="underline-offset-4 hover:underline"
                                                        >
                                                            {count.entry.number}
                                                        </Link>
                                                    )}
                                                </TableCell>
                                            </TableRow>
                                        ))}
                                    </TableBody>
                                </Table>
                            </div>
                        )}
                    </section>
                </div>
            )}
        </Page>
    );
}

/** Counts a kas: the server says the difference while the amount is typed and books it on submit. */
function CountForm({ accounts, difference }: { accounts: CashAccount[]; difference: number | null }) {
    const t = useMessages();
    const k = t.kas;
    const { money, signed } = useFormat();
    const { errors } = usePage<{ errors: Record<string, string> }>().props;
    const error = (field: string) => errors[field] && validationMessage(t, errors[field]);
    const [chosen, setChosen] = useState(String(accounts[0]?.id ?? ''));
    const [counted, setCounted] = useState<number | null>(null);
    const [reason, setReason] = useState('');
    const [processing, setProcessing] = useState(false);
    const account = accounts.find((item) => String(item.id) === chosen);

    useEffect(() => {
        if (counted === null) {
            return;
        }
        const timer = setTimeout(
            () =>
                router.reload({
                    data: { rekening: chosen, geteld: counted },
                    only: ['difference'],
                }),
            250,
        );
        return () => clearTimeout(timer);
    }, [chosen, counted]);

    const shown = counted === null ? null : difference;

    return (
        <Card className="w-full max-w-xl">
            <CardHeader>
                <CardTitle>
                    <h2>{k.count}</h2>
                </CardTitle>
                <CardDescription>{k.countLine}</CardDescription>
            </CardHeader>
            <form
                noValidate
                className="flex flex-col gap-6"
                onSubmit={(event) => {
                    event.preventDefault();
                    router.post(
                        '/boekingen/kas',
                        { account: Number(chosen), counted, reason: reason.trim() === '' ? null : reason },
                        {
                            preserveScroll: true,
                            onStart: () => setProcessing(true),
                            onFinish: () => setProcessing(false),
                            onSuccess: () => {
                                setReason('');
                            },
                        },
                    );
                }}
            >
                <CardContent>
                    <FieldGroup>
                        <Field data-invalid={errors.account ? true : undefined}>
                            <FieldLabel htmlFor="kas-account">{k.account}</FieldLabel>
                            <Select
                                value={chosen}
                                onValueChange={(value) => setChosen(String(value))}
                                items={accounts.map((item) => ({
                                    value: String(item.id),
                                    label: `${item.number} ${item.name}`,
                                }))}
                            >
                                <SelectTrigger id="kas-account" className="w-full">
                                    <SelectValue />
                                </SelectTrigger>
                                <SelectContent>
                                    {accounts.map((item) => (
                                        <SelectItem key={item.id} value={String(item.id)}>
                                            {item.number} {item.name}
                                        </SelectItem>
                                    ))}
                                </SelectContent>
                            </Select>
                            <FieldError>{error('account')}</FieldError>
                        </Field>
                        <dl className="flex justify-between gap-4">
                            <dt className="text-muted-foreground">{k.inBooks}</dt>
                            <dd className="tabular-nums">{account ? money(account.saldo) : ''}</dd>
                        </dl>
                        <AmountInput name="counted" label={k.counted} onCents={setCounted} error={error('counted')} />
                        <p role="status" className="flex items-center gap-2 font-medium tabular-nums">
                            {shown === null ? null : shown === 0 ? (
                                <>
                                    <CircleCheckIcon aria-hidden className="size-4 text-primary" />
                                    {k.noDifference}
                                </>
                            ) : (
                                <>
                                    <CircleAlertIcon aria-hidden className="size-4" />
                                    {k.difference} {signed(shown)}
                                </>
                            )}
                        </p>
                        {shown !== null && shown !== 0 && (
                            <Field data-invalid={errors.reason ? true : undefined}>
                                <FieldLabel htmlFor="kas-reason">{k.reason}</FieldLabel>
                                <Textarea
                                    id="kas-reason"
                                    required
                                    value={reason}
                                    onChange={(event) => setReason(event.target.value)}
                                    aria-invalid={errors.reason ? true : undefined}
                                />
                                <FieldError>{error('reason')}</FieldError>
                            </Field>
                        )}
                    </FieldGroup>
                </CardContent>
                <CardFooter>
                    <Button type="submit" disabled={counted === null || processing}>
                        {k.submit}
                    </Button>
                </CardFooter>
            </form>
        </Card>
    );
}
