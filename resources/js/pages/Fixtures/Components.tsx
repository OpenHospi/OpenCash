// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { usePage } from '@inertiajs/react';
import { CircleAlertIcon, CircleCheckIcon, InfoIcon } from 'lucide-react';

import { Gallery } from './gallery';

import { AccountSearch, type Account } from '@/components/AccountSearch';
import { AmountInput } from '@/components/AmountInput';
import { DatePicker } from '@/components/DatePicker';
import { Page } from '@/components/page';
import { Alert, AlertAction, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { FieldGroup } from '@/components/ui/field';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useFormat, useMessages, validationMessage } from '@/lang';
import { Form } from '@/lib/form';

// Every shared component once, for the browser journeys (tests/e2e/components.spec.ts), then every
// shadcn/ui component in its variants and states. The page is test data: it exists only in a
// `--mode e2e` build and its route only in the local environment.
export default function Components({ accounts }: { accounts: Account[] }) {
    const t = useMessages();
    const { locale } = usePage().props;
    const { money } = useFormat();
    const day = new Intl.DateTimeFormat(locale, { dateStyle: 'short', timeZone: 'UTC' });
    const lines = [
        { date: '2026-03-01', description: 'Contributie', cents: 125000 },
        { date: '2026-03-02', description: 'Drukwerk', cents: -1250 },
    ];

    return (
        <Page title="Onderdelen">
            <div className="grid w-full max-w-xl gap-3">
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
                <Alert variant="attention">
                    <InfoIcon />
                    <AlertTitle>Actie nodig</AlertTitle>
                    <AlertDescription>De koppeling met de bank verloopt over 7 dagen.</AlertDescription>
                    <AlertAction>
                        <Button size="sm">Vernieuwen</Button>
                    </AlertAction>
                </Alert>
                <Alert variant="destructive" className="border-l-4 border-l-brand-accent">
                    <CircleAlertIcon />
                    <AlertTitle>Fout</AlertTitle>
                    <AlertDescription>Debet en credit verschillen € 12,50.</AlertDescription>
                </Alert>
            </div>

            <Card className="w-full max-w-xl">
                <CardHeader>
                    <CardTitle>Boeking</CardTitle>
                    <CardDescription>Geld ontvangen of betaald, op één rekening.</CardDescription>
                </CardHeader>
                <CardContent>
                    <Form action="/_fixtures/components" method="put">
                        {({ errors }) => (
                            <FieldGroup>
                                <DatePicker
                                    name="date"
                                    label="Datum"
                                    error={errors.date && validationMessage(t, errors.date)}
                                />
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

            <Card className="w-full max-w-xl">
                <CardHeader>
                    <CardTitle id="grootboek-kas">Grootboek 1000 Kas</CardTitle>
                </CardHeader>
                <CardContent>
                    <Table aria-labelledby="grootboek-kas">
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
                                    <TableCell className="text-right tabular-nums">{money(line.cents)}</TableCell>
                                </TableRow>
                            ))}
                        </TableBody>
                    </Table>
                </CardContent>
            </Card>
            <Gallery />
        </Page>
    );
}
