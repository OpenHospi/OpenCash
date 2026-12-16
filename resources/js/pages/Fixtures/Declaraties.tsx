// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { Link } from '@inertiajs/react';
import { PlusIcon } from 'lucide-react';

import { AmountInput } from '@/components/AmountInput';
import { DatePicker } from '@/components/DatePicker';
import { type DeclaratieStatus, StatusBadge } from '@/components/declaratie-status';
import { FormDialog } from '@/components/form-dialog';
import { Page } from '@/components/page';
import { Button } from '@/components/ui/button';
import { Field, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useFormat, useMessages } from '@/lang';

interface Declaratie {
    id: number;
    href: string;
    date: string;
    description: string;
    cents: number;
    status: DeclaratieStatus;
    reason?: string;
}

// The member's own declaraties, with the form to submit a new one.
export default function Declaraties({ declaraties }: { declaraties: Declaratie[] }) {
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
                    <Field>
                        <FieldLabel htmlFor="declaratie-receipt">{t.declaraties.receipt}</FieldLabel>
                        <Input id="declaratie-receipt" type="file" accept="image/*,.pdf" required />
                    </Field>
                    <DatePicker name="date" label={t.common.date} />
                    <AmountInput name="amount" label={t.common.amount} />
                    <Field>
                        <FieldLabel htmlFor="declaratie-description">{t.common.description}</FieldLabel>
                        <Input id="declaratie-description" required />
                    </Field>
                    <Field>
                        <FieldLabel htmlFor="declaratie-iban">{t.declaraties.iban}</FieldLabel>
                        <Input id="declaratie-iban" autoComplete="off" spellCheck={false} required />
                    </Field>
                    <Field>
                        <FieldLabel htmlFor="declaratie-holder">{t.declaraties.holder}</FieldLabel>
                        <Input id="declaratie-holder" autoComplete="name" required />
                    </Field>
                </FormDialog>
            }
        >
            <div className="overflow-x-auto rounded-lg border">
                <Table>
                    <TableCaption className="sr-only">{t.declaraties.caption}</TableCaption>
                    <TableHeader className="bg-muted">
                        <TableRow>
                            <TableHead scope="col" className="hidden sm:table-cell">
                                {t.common.date}
                            </TableHead>
                            <TableHead scope="col">{t.common.description}</TableHead>
                            <TableHead scope="col" className="text-right">
                                {t.common.amount}
                            </TableHead>
                            <TableHead scope="col">{t.common.status}</TableHead>
                        </TableRow>
                    </TableHeader>
                    <TableBody>
                        {declaraties.map((declaratie) => {
                            return (
                                <TableRow key={declaratie.id}>
                                    <TableCell className="hidden tabular-nums sm:table-cell">
                                        {format.date(declaratie.date)}
                                    </TableCell>
                                    <TableCell className="whitespace-normal">
                                        <Link
                                            href={declaratie.href}
                                            className="underline-offset-4 hover:underline"
                                            aria-label={t.declaraties.open(declaratie.description)}
                                        >
                                            {declaratie.description}
                                        </Link>
                                        <div className="text-muted-foreground tabular-nums sm:hidden">
                                            {format.date(declaratie.date)}
                                        </div>
                                        {declaratie.reason && (
                                            <div className="text-muted-foreground">{declaratie.reason}</div>
                                        )}
                                    </TableCell>
                                    <TableCell className="text-right tabular-nums">
                                        {format.money(declaratie.cents)}
                                    </TableCell>
                                    <TableCell>
                                        <StatusBadge status={declaratie.status} />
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
