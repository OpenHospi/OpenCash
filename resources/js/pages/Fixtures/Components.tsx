// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { Form, Head, usePage } from '@inertiajs/react';
import { CircleAlertIcon, CircleCheckIcon, InfoIcon } from 'lucide-react';
import { useId } from 'react';

import { AccountSearch, type Account } from '@/components/AccountSearch';
import { AmountInput } from '@/components/AmountInput';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useMessages, validationMessage } from '@/lang';

// Every shared component once, for the browser journeys (tests/e2e/components.spec.ts). The page is
// test data: it exists only in a `--mode e2e` build and its route only in the local environment.
export default function Components({ accounts }: { accounts: Account[] }) {
    const t = useMessages();
    const { locale } = usePage().props;
    const dateId = useId();
    const euros = new Intl.NumberFormat(locale, { style: 'currency', currency: 'EUR' });
    const day = new Intl.DateTimeFormat(locale, { dateStyle: 'short', timeZone: 'UTC' });
    const lines = [
        { date: '2026-03-01', description: 'Contributie', cents: 125000 },
        { date: '2026-03-02', description: 'Drukwerk', cents: -1250 },
    ];

    return (
        <>
            <Head title="Onderdelen" />
            <h1 className="text-2xl font-semibold">Onderdelen</h1>
            <div className="grid max-w-2xl gap-3">
                <Alert role="status">
                    <InfoIcon />
                    <AlertTitle>Let op</AlertTitle>
                    <AlertDescription>Het boekjaar 2026 is open.</AlertDescription>
                </Alert>
                <Alert role="status">
                    <CircleCheckIcon />
                    <AlertTitle>Gelukt</AlertTitle>
                    <AlertDescription>Journaalpost geboekt.</AlertDescription>
                </Alert>
                <Alert variant="destructive" className="border-l-4 border-l-brand-accent">
                    <CircleAlertIcon />
                    <AlertTitle>Fout</AlertTitle>
                    <AlertDescription>Debet en credit verschillen € 12,50.</AlertDescription>
                </Alert>
            </div>

            <Card className="max-w-2xl">
                <CardHeader>
                    <CardTitle>Boeking</CardTitle>
                </CardHeader>
                <CardContent>
                    <Form action="/_fixtures/components" method="put">
                        {({ errors }) => (
                            <FieldGroup>
                                <Field data-invalid={errors.date ? true : undefined}>
                                    <FieldLabel htmlFor={dateId}>Datum</FieldLabel>
                                    <Input id={dateId} name="date" type="date" required />
                                    <FieldError>{errors.date && validationMessage(t, errors.date)}</FieldError>
                                </Field>
                                <AccountSearch
                                    name="account"
                                    label="Rekening"
                                    accounts={accounts}
                                    error={errors.account && validationMessage(t, errors.account)}
                                />
                                <AmountInput
                                    name="amount"
                                    label="Bedrag"
                                    error={errors.amount && validationMessage(t, errors.amount)}
                                />
                                <Button type="submit" className="self-start">
                                    Boeken
                                </Button>
                            </FieldGroup>
                        )}
                    </Form>
                </CardContent>
            </Card>

            <Card className="max-w-2xl">
                <CardContent>
                    <Table>
                        <TableCaption>Grootboek 1000 Kas</TableCaption>
                        <TableHeader>
                            <TableRow>
                                <TableHead scope="col">Datum</TableHead>
                                <TableHead scope="col">Omschrijving</TableHead>
                                <TableHead scope="col" className="text-right">
                                    Bedrag
                                </TableHead>
                            </TableRow>
                        </TableHeader>
                        <TableBody>
                            {lines.map((line) => (
                                <TableRow key={line.date}>
                                    <TableCell>{day.format(new Date(line.date))}</TableCell>
                                    <TableCell>{line.description}</TableCell>
                                    <TableCell className="text-right tabular-nums">
                                        {euros.format(line.cents / 100)}
                                    </TableCell>
                                </TableRow>
                            ))}
                        </TableBody>
                    </Table>
                </CardContent>
            </Card>
        </>
    );
}
