// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { Link } from '@inertiajs/react';
import { CircleAlertIcon, CircleCheckIcon } from 'lucide-react';
import { useState } from 'react';

import { AmountInput } from '@/components/AmountInput';
import { Page } from '@/components/page';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, FieldGroup, FieldLabel } from '@/components/ui/field';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { Textarea } from '@/components/ui/textarea';
import { useFormat, useMessages } from '@/lang';

interface CashAccount {
    number: string;
    name: string;
    saldo: number;
}
interface Count {
    date: string;
    account: string;
    counted: number;
    difference: number;
    reason: string | null;
    entry: string | null;
}

/** Shows the kas and a kasopname: count the money, and book a difference with a reason. */
export default function Kas({
    canBook,
    accounts,
    counts,
}: {
    canBook: boolean;
    accounts: CashAccount[];
    counts: Count[];
}) {
    const t = useMessages();
    const k = t.kas;
    const { date, money } = useFormat();
    const [chosen, setChosen] = useState(accounts[0]?.number ?? '');
    const [counted, setCounted] = useState<number | null>(null);
    const account = accounts.find((item) => item.number === chosen);
    // NOTE: no specification governs this: our own design. The difference only guides the count in
    // whole cents; the server computes and books it.
    const difference = account && counted !== null ? counted - account.saldo : null;

    return (
        <Page title={t.navigation.kas} crumbs={[{ label: t.navigation.boekingen, href: '/_fixtures/boekingen' }]}>
            <div className="grid grid-cols-1 items-start gap-6 xl:grid-cols-2">
                {canBook && (
                    <Card>
                        <CardHeader>
                            <CardTitle>{k.count}</CardTitle>
                            <CardDescription>{k.countLine}</CardDescription>
                        </CardHeader>
                        <form onSubmit={(event) => event.preventDefault()} className="flex flex-col gap-6">
                            <CardContent>
                                <FieldGroup>
                                    <Field>
                                        <FieldLabel htmlFor="kas-account">{k.account}</FieldLabel>
                                        <Select
                                            value={chosen}
                                            onValueChange={(value) => setChosen(String(value))}
                                            items={accounts.map((item) => ({ value: item.number, label: item.name }))}
                                        >
                                            <SelectTrigger id="kas-account" className="w-full">
                                                <SelectValue />
                                            </SelectTrigger>
                                            <SelectContent>
                                                {accounts.map((item) => (
                                                    <SelectItem key={item.number} value={item.number}>
                                                        {item.name}
                                                    </SelectItem>
                                                ))}
                                            </SelectContent>
                                        </Select>
                                    </Field>
                                    <dl className="flex justify-between gap-4">
                                        <dt className="text-muted-foreground">{k.inBooks}</dt>
                                        <dd className="tabular-nums">{account ? money(account.saldo) : ''}</dd>
                                    </dl>
                                    <AmountInput name="counted" label={k.counted} onCents={setCounted} />
                                    <p aria-live="polite" className="flex items-center gap-2 font-medium tabular-nums">
                                        {difference === null ? null : difference === 0 ? (
                                            <>
                                                <CircleCheckIcon className="size-4 text-primary" />
                                                {k.noDifference}
                                            </>
                                        ) : (
                                            <>
                                                <CircleAlertIcon className="size-4" />
                                                {k.difference} {money(difference)}
                                            </>
                                        )}
                                    </p>
                                    {difference !== null && difference !== 0 && (
                                        <Field>
                                            <FieldLabel htmlFor="kas-reason">{k.reason}</FieldLabel>
                                            <Textarea id="kas-reason" required />
                                        </Field>
                                    )}
                                </FieldGroup>
                            </CardContent>
                            <CardFooter>
                                <Button type="submit" disabled={counted === null}>
                                    {k.submit}
                                </Button>
                            </CardFooter>
                        </form>
                    </Card>
                )}
                <section aria-labelledby="history" className="flex flex-col gap-3">
                    <h2 id="history" className="font-medium">
                        {k.history}
                    </h2>
                    <div className="overflow-x-auto rounded-lg border">
                        <Table>
                            <TableCaption className="sr-only">{k.history}</TableCaption>
                            <TableHeader className="bg-muted">
                                <TableRow>
                                    <TableHead scope="col">{t.common.date}</TableHead>
                                    <TableHead scope="col" className="text-right">
                                        {k.counted}
                                    </TableHead>
                                    <TableHead scope="col" className="text-right">
                                        {k.difference}
                                    </TableHead>
                                    <TableHead scope="col">{k.reason}</TableHead>
                                </TableRow>
                            </TableHeader>
                            <TableBody>
                                {counts.map((count) => (
                                    <TableRow key={count.date}>
                                        <TableCell className="tabular-nums">
                                            {count.entry ? (
                                                <Link
                                                    data-stretched="row"
                                                    href={`/_fixtures/boekingen/${count.entry}`}
                                                    className="underline-offset-4 hover:underline"
                                                >
                                                    {date(count.date)}
                                                </Link>
                                            ) : (
                                                date(count.date)
                                            )}
                                        </TableCell>
                                        <TableCell className="text-right tabular-nums">
                                            {money(count.counted)}
                                        </TableCell>
                                        <TableCell className="text-right tabular-nums">
                                            {count.difference ? money(count.difference) : k.noDifference}
                                        </TableCell>
                                        <TableCell className="whitespace-normal">{count.reason ?? ''}</TableCell>
                                    </TableRow>
                                ))}
                            </TableBody>
                        </Table>
                    </div>
                </section>
            </div>
        </Page>
    );
}
