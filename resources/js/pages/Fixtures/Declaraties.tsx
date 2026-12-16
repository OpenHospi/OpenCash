// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { BanknoteIcon, CircleCheckIcon, CircleXIcon, ClockIcon, PlusIcon } from 'lucide-react';

import { AmountInput } from '@/components/AmountInput';
import { DatePicker } from '@/components/DatePicker';
import { FormDialog } from '@/components/form-dialog';
import { Page } from '@/components/page';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Field, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useFormat, useMessages } from '@/lang';
import type { Messages } from '@/lang/nl';

type Status = keyof Messages['declaraties']['status'];

interface Declaratie {
    id: number;
    date: string;
    description: string;
    commissie: string;
    cents: number;
    status: Status;
    reason?: string;
}

const statusIcons = {
    ingediend: ClockIcon,
    goedgekeurd: CircleCheckIcon,
    afgewezen: CircleXIcon,
    uitbetaald: BanknoteIcon,
};

// The member's own declaraties, with the form to submit a new one.
export default function Declaraties({ commissies, declaraties }: { commissies: string[]; declaraties: Declaratie[] }) {
    const t = useMessages();
    const format = useFormat();

    return (
        <Page
            title={t.navigation.declaraties}
            action={
                <FormDialog
                    trigger={
                        <Button>
                            <PlusIcon data-icon="inline-start" />
                            {t.declaraties.new}
                        </Button>
                    }
                    title={t.declaraties.new}
                    submit={t.declaraties.submit}
                >
                    <DatePicker name="date" label={t.common.date} />
                    <Field>
                        <FieldLabel htmlFor="declaratie-description">{t.common.description}</FieldLabel>
                        <Input id="declaratie-description" required />
                    </Field>
                    <AmountInput name="amount" label={t.common.amount} />
                    <Field>
                        <FieldLabel htmlFor="declaratie-commissie">{t.common.commissie}</FieldLabel>
                        <Select items={commissies.map((value) => ({ value, label: value }))}>
                            <SelectTrigger id="declaratie-commissie">
                                <SelectValue />
                            </SelectTrigger>
                            <SelectContent>
                                {commissies.map((value) => (
                                    <SelectItem key={value} value={value}>
                                        {value}
                                    </SelectItem>
                                ))}
                            </SelectContent>
                        </Select>
                    </Field>
                    <Field>
                        <FieldLabel htmlFor="declaratie-iban">{t.declaraties.iban}</FieldLabel>
                        <Input id="declaratie-iban" autoComplete="off" spellCheck={false} required />
                    </Field>
                    <Field>
                        <FieldLabel htmlFor="declaratie-receipt">{t.declaraties.receipt}</FieldLabel>
                        <Input id="declaratie-receipt" type="file" accept="image/*,.pdf" required />
                    </Field>
                </FormDialog>
            }
        >
            <div className="overflow-x-auto rounded-lg border">
                <Table>
                    <TableCaption className="sr-only">{t.declaraties.caption}</TableCaption>
                    <TableHeader className="bg-muted">
                        <TableRow>
                            <TableHead scope="col">{t.common.date}</TableHead>
                            <TableHead scope="col">{t.common.description}</TableHead>
                            <TableHead scope="col" className="hidden md:table-cell">
                                {t.common.commissie}
                            </TableHead>
                            <TableHead scope="col" className="text-right">
                                {t.common.amount}
                            </TableHead>
                            <TableHead scope="col">{t.common.status}</TableHead>
                        </TableRow>
                    </TableHeader>
                    <TableBody>
                        {declaraties.map((declaratie) => {
                            const Icon = statusIcons[declaratie.status];
                            return (
                                <TableRow key={declaratie.id}>
                                    <TableCell className="tabular-nums">{format.date(declaratie.date)}</TableCell>
                                    <TableCell className="whitespace-normal">
                                        {declaratie.description}
                                        {declaratie.reason && (
                                            <div className="text-muted-foreground">{declaratie.reason}</div>
                                        )}
                                    </TableCell>
                                    <TableCell className="hidden md:table-cell">{declaratie.commissie}</TableCell>
                                    <TableCell className="text-right tabular-nums">
                                        {format.money(declaratie.cents)}
                                    </TableCell>
                                    <TableCell>
                                        <Badge variant={declaratie.status === 'ingediend' ? 'outline' : 'secondary'}>
                                            <Icon />
                                            {t.declaraties.status[declaratie.status]}
                                        </Badge>
                                    </TableCell>
                                </TableRow>
                            );
                        })}
                    </TableBody>
                </Table>
            </div>
        </Page>
    );
}
