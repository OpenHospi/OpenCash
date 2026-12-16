// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { CircleAlertIcon, CircleCheckIcon, PlusIcon } from 'lucide-react';

import { AmountInput } from '@/components/AmountInput';
import { DatePicker } from '@/components/DatePicker';
import { FormDialog } from '@/components/form-dialog';
import { Page } from '@/components/page';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Field, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Progress } from '@/components/ui/progress';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs';
import { useFormat, useMessages } from '@/lang';
import type { Messages } from '@/lang/nl';

type Kind = keyof Messages['personen']['kinds'];
type Status = 'within' | 'near' | 'overMonth' | 'overYear';

interface Payment {
    recipient: string;
    date: string;
    cents: number;
    months: string;
    kind: Kind;
    counted: boolean;
}
interface Person {
    name: string;
    adult: boolean;
    total: number;
    percent: number;
    status: Status;
}

/** Shows the register of payments to people and, per person, the calendar year against the limits of the vrijwilligersregeling. */
export default function Personen({
    canBook,
    year,
    limits,
    payments,
    people,
}: {
    canBook: boolean;
    year: number;
    limits: { month: number; year: number };
    payments: Payment[];
    people: Person[];
}) {
    const t = useMessages();
    const p = t.personen;
    const { date, money } = useFormat();
    const kinds = (Object.keys(p.kinds) as Kind[]).map((value) => ({ value, label: p.kinds[value] }));

    return (
        <Page
            title={t.navigation.betalingenAanPersonen}
            crumbs={[{ label: t.navigation.declaraties, href: '/_fixtures/declaraties' }]}
            action={
                canBook && (
                    <FormDialog
                        trigger={
                            <Button>
                                <PlusIcon data-icon="inline-start" />
                                {p.add}
                            </Button>
                        }
                        title={p.add}
                        submit={t.common.save}
                    >
                        <Field>
                            <FieldLabel htmlFor="recipient">{p.recipient}</FieldLabel>
                            <Input id="recipient" required />
                        </Field>
                        <Field>
                            <FieldLabel htmlFor="payment-kind">{p.kind}</FieldLabel>
                            <Select items={kinds} defaultValue={kinds[0]?.value}>
                                <SelectTrigger id="payment-kind" className="w-full">
                                    <SelectValue />
                                </SelectTrigger>
                                <SelectContent>
                                    {kinds.map((kind) => (
                                        <SelectItem key={kind.value} value={kind.value}>
                                            {kind.label}
                                        </SelectItem>
                                    ))}
                                </SelectContent>
                            </Select>
                        </Field>
                        <DatePicker name="date" label={t.common.date} />
                        <AmountInput name="cents" label={t.common.amount} />
                        <Field>
                            <FieldLabel htmlFor="months">{p.months}</FieldLabel>
                            <Input id="months" required />
                        </Field>
                        <Field>
                            <FieldLabel htmlFor="hours">{p.hours}</FieldLabel>
                            <Input id="hours" type="number" min={0} inputMode="numeric" className="max-w-24" />
                        </Field>
                    </FormDialog>
                )
            }
        >
            <Tabs defaultValue="year">
                <TabsList>
                    <TabsTrigger value="year">{p.year}</TabsTrigger>
                    <TabsTrigger value="register">{p.register}</TabsTrigger>
                </TabsList>
                <TabsContent value="year" className="flex flex-col gap-3 pt-2">
                    <div className="flex flex-wrap gap-2">
                        <Badge variant="outline">
                            {p.calendarYear} {year}
                        </Badge>
                        <Badge variant="outline">{p.limitMonth(money(limits.month))}</Badge>
                        <Badge variant="outline">{p.limitYear(money(limits.year))}</Badge>
                    </div>
                    <div className="overflow-x-auto rounded-lg border">
                        <Table>
                            <TableCaption>{p.source}</TableCaption>
                            <TableHeader className="bg-muted">
                                <TableRow>
                                    <TableHead scope="col">{p.recipient}</TableHead>
                                    <TableHead scope="col" className="hidden sm:table-cell">
                                        {p.adult}
                                    </TableHead>
                                    <TableHead scope="col" className="text-right">
                                        {t.common.total}
                                    </TableHead>
                                    <TableHead scope="col" className="w-56">
                                        {t.common.status}
                                    </TableHead>
                                </TableRow>
                            </TableHeader>
                            <TableBody>
                                {people.map((person) => (
                                    <TableRow key={person.name}>
                                        <TableHead scope="row" className="font-normal whitespace-normal">
                                            {person.name}
                                        </TableHead>
                                        <TableCell className="hidden sm:table-cell">
                                            {person.adult ? t.common.yes : t.common.no}
                                        </TableCell>
                                        <TableCell className="text-right tabular-nums">{money(person.total)}</TableCell>
                                        <TableCell>
                                            <div className="flex flex-col gap-1">
                                                {person.status === 'within' ? (
                                                    <span className="flex items-center gap-1 text-sm">
                                                        <CircleCheckIcon className="size-4 text-primary" />
                                                        {p.within}
                                                    </span>
                                                ) : (
                                                    <Badge className="bg-brand-accent text-on-brand-accent">
                                                        <CircleAlertIcon />
                                                        {p[person.status]}
                                                    </Badge>
                                                )}
                                                <Progress
                                                    value={Math.min(person.percent, 100)}
                                                    aria-label={`${person.percent}%`}
                                                />
                                            </div>
                                        </TableCell>
                                    </TableRow>
                                ))}
                            </TableBody>
                        </Table>
                    </div>
                </TabsContent>
                <TabsContent value="register" className="pt-2">
                    <div className="overflow-x-auto rounded-lg border">
                        <Table>
                            <TableCaption className="sr-only">{p.caption}</TableCaption>
                            <TableHeader className="bg-muted">
                                <TableRow>
                                    <TableHead scope="col">{p.recipient}</TableHead>
                                    <TableHead scope="col">{t.common.date}</TableHead>
                                    <TableHead scope="col" className="hidden md:table-cell">
                                        {p.kind}
                                    </TableHead>
                                    <TableHead scope="col" className="hidden lg:table-cell">
                                        {p.months}
                                    </TableHead>
                                    <TableHead scope="col" className="text-right">
                                        {t.common.amount}
                                    </TableHead>
                                    <TableHead scope="col" className="hidden sm:table-cell">
                                        {p.counted}
                                    </TableHead>
                                </TableRow>
                            </TableHeader>
                            <TableBody>
                                {payments.map((payment) => (
                                    <TableRow key={`${payment.recipient}-${payment.date}`}>
                                        <TableCell>{payment.recipient}</TableCell>
                                        <TableCell className="tabular-nums">{date(payment.date)}</TableCell>
                                        <TableCell className="hidden md:table-cell">{p.kinds[payment.kind]}</TableCell>
                                        <TableCell className="hidden lg:table-cell">{payment.months}</TableCell>
                                        <TableCell className="text-right tabular-nums">
                                            {money(payment.cents)}
                                        </TableCell>
                                        <TableCell className="hidden sm:table-cell">
                                            {payment.counted ? t.common.yes : t.common.no}
                                        </TableCell>
                                    </TableRow>
                                ))}
                            </TableBody>
                        </Table>
                    </div>
                </TabsContent>
            </Tabs>
        </Page>
    );
}
