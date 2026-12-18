// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, useForm } from '@inertiajs/react';
import { PlusIcon } from 'lucide-react';
import { useState } from 'react';

import { AmountInput } from '@/components/AmountInput';
import { type DeclaratieStatus, StatusBadge } from '@/components/declaratie-status';
import { FormDialog } from '@/components/form-dialog';
import { Page } from '@/components/page';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Empty, EmptyHeader, EmptyTitle } from '@/components/ui/empty';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useFormat, useMessages, validationMessage } from '@/lang';

interface Declaratie {
    id: number;
    href: string;
    date: string;
    description: string;
    cents: number;
    status: DeclaratieStatus;
    reason: string | null;
}

/** The IBAN of the member's last declaratie, with only its last digits shown, and its holder. */
interface Previous {
    iban: { shown: string; end: string };
    holder: string;
}

/** The member's IBAN from Congressus, with the member's own name as its holder. */
interface Prefill {
    iban: string;
    holder: string;
}

const DECLARATIES = '/declaraties';

/** The member's own declaraties, with the form to hand in a new one. */
export default function Declaraties({
    declaraties,
    previous,
    prefill,
}: {
    declaraties: Declaratie[];
    previous: Previous | null;
    /** The member's IBAN from Congressus, which fills the IBAN field for the member to confirm. */
    prefill: Prefill | null;
}) {
    const t = useMessages();
    const format = useFormat();

    return (
        <Page title={t.navigation.declaraties} action={<Submit previous={previous} prefill={prefill} />}>
            {declaraties.length === 0 ? (
                <Empty className="border">
                    <EmptyHeader>
                        <EmptyTitle>{t.declaraties.empty}</EmptyTitle>
                    </EmptyHeader>
                </Empty>
            ) : (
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
                            {declaraties.map((declaratie) => (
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
                            ))}
                        </TableBody>
                    </Table>
                </div>
            )}
        </Page>
    );
}

interface Form {
    receipt: File | null;
    date: string;
    cents: number | null;
    description: string;
    reuse: boolean;
    iban: string;
    holder: string;
}

/** Hands in a declaratie: the receipt, date, amount, description, and the IBAN with its holder. */
function Submit({ previous, prefill }: { previous: Previous | null; prefill: Prefill | null }) {
    const t = useMessages();
    const d = t.declaraties;
    const [open, setOpen] = useState(false);
    const form = useForm<Form>({
        receipt: null,
        date: '',
        cents: null,
        description: '',
        reuse: false,
        iban: prefill?.iban ?? '',
        holder: prefill?.holder ?? '',
    });
    const errors: Partial<Record<string, string>> = form.errors;
    const error = (field: string) => errors[field] && validationMessage(t, errors[field]);

    return (
        <FormDialog
            open={open}
            onOpenChange={(next) => {
                setOpen(next);
                if (!next) form.reset();
            }}
            trigger={
                <Button>
                    <PlusIcon data-icon="inline-start" />
                    {d.new}
                </Button>
            }
            title={d.new}
            submit={d.submit}
            onSubmit={() => {
                form.transform((data) => ({
                    ...data,
                    iban: data.reuse ? null : data.iban,
                    holder: data.reuse ? null : data.holder,
                }));
                form.post(DECLARATIES, { forceFormData: true, onSuccess: () => setOpen(false) });
            }}
        >
            <Field data-invalid={error('receipt') ? true : undefined}>
                <FieldLabel htmlFor="declaratie-receipt">{d.receipt}</FieldLabel>
                <Input
                    id="declaratie-receipt"
                    type="file"
                    accept="image/jpeg,image/png,image/webp,image/heic,image/heif,application/pdf"
                    required
                    aria-invalid={error('receipt') ? true : undefined}
                    onChange={(event) => form.setData('receipt', event.currentTarget.files?.[0] ?? null)}
                />
                <FieldError>{error('receipt')}</FieldError>
            </Field>
            <Field data-invalid={error('date') ? true : undefined}>
                <FieldLabel htmlFor="declaratie-date">{d.date}</FieldLabel>
                <Input
                    id="declaratie-date"
                    type="date"
                    required
                    value={form.data.date}
                    aria-invalid={error('date') ? true : undefined}
                    onChange={(event) => form.setData('date', event.currentTarget.value)}
                />
                <FieldError>{error('date')}</FieldError>
            </Field>
            <AmountInput
                label={t.common.amount}
                error={error('cents')}
                onCents={(cents) => form.setData('cents', cents)}
            />
            <Field data-invalid={error('description') ? true : undefined}>
                <FieldLabel htmlFor="declaratie-description">{t.common.description}</FieldLabel>
                <Input
                    id="declaratie-description"
                    required
                    maxLength={500}
                    value={form.data.description}
                    aria-invalid={error('description') ? true : undefined}
                    onChange={(event) => form.setData('description', event.currentTarget.value)}
                />
                <FieldError>{error('description')}</FieldError>
            </Field>
            {previous && (
                <Field orientation="horizontal">
                    <Checkbox
                        id="declaratie-reuse"
                        checked={form.data.reuse}
                        onCheckedChange={(checked) => form.setData('reuse', checked === true)}
                    />
                    <FieldLabel htmlFor="declaratie-reuse" className="font-normal">
                        <span>
                            <span aria-hidden>{d.reuse(previous.iban.shown)}</span>
                            <span className="sr-only">{d.reuse(previous.iban.end)}</span>
                            <span className="block text-muted-foreground">{d.holderOf(previous.holder)}</span>
                        </span>
                    </FieldLabel>
                </Field>
            )}
            {!form.data.reuse && (
                <>
                    <Field data-invalid={error('iban') ? true : undefined}>
                        <FieldLabel htmlFor="declaratie-iban">{d.iban}</FieldLabel>
                        <Input
                            id="declaratie-iban"
                            autoComplete="off"
                            spellCheck={false}
                            required
                            maxLength={42}
                            value={form.data.iban}
                            aria-invalid={error('iban') ? true : undefined}
                            onChange={(event) => form.setData('iban', event.currentTarget.value)}
                        />
                        <FieldError>{error('iban')}</FieldError>
                    </Field>
                    <Field data-invalid={error('holder') ? true : undefined}>
                        <FieldLabel htmlFor="declaratie-holder">{d.holder}</FieldLabel>
                        <Input
                            id="declaratie-holder"
                            autoComplete="name"
                            required
                            maxLength={200}
                            value={form.data.holder}
                            aria-invalid={error('holder') ? true : undefined}
                            onChange={(event) => form.setData('holder', event.currentTarget.value)}
                        />
                        <FieldError>{error('holder')}</FieldError>
                    </Field>
                </>
            )}
        </FormDialog>
    );
}
