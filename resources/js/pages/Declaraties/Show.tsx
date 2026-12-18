// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { useForm } from '@inertiajs/react';
import { CheckIcon, FileTextIcon, TriangleAlertIcon, XIcon } from 'lucide-react';
import { useState } from 'react';

import { type Account, AccountSearch } from '@/components/AccountSearch';
import { AmountInput } from '@/components/AmountInput';
import { type Budgets, BudgetNote } from '@/components/budget-note';
import { type DeclaratieStatus, StatusBadge } from '@/components/declaratie-status';
import { FormDialog } from '@/components/form-dialog';
import { type Numbered, NumberedSelect } from '@/components/numbered-select';
import { Page } from '@/components/page';
import { type Subkostenplaatsen, SubkostenplaatsSelect } from '@/components/subkostenplaats-select';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox } from '@/components/ui/checkbox';
import { Empty, EmptyHeader, EmptyMedia, EmptyTitle } from '@/components/ui/empty';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { RadioGroup, RadioGroupItem } from '@/components/ui/radio-group';
import {
    Table,
    TableBody,
    TableCaption,
    TableCell,
    TableFooter,
    TableHead,
    TableHeader,
    TableRow,
} from '@/components/ui/table';
import { Textarea } from '@/components/ui/textarea';
import { useFormat, useMessages, validationMessage } from '@/lang';
import { btwIn } from '@/money';

type Kind = 'aankoop' | 'eigen_kosten';

interface Declaratie {
    id: number;
    description: string;
    status: DeclaratieStatus;
    by: string;
    at: string;
    date: string;
    total: number;
    kind: Kind | null;
    /** Whoever reads every declaratie sees that the submitter used this IBAN for the first time. */
    newIban: boolean;
    /** Why the member handed it in past the deadline; null when it came on time. */
    lateReason: string | null;
    /** The IBAN in full with its holder for whoever reads every declaratie, else only its last digits. */
    iban: { shown: string; holder: string } | { shown: string; end: string } | null;
    lines: { category: string; kostenplaats: string | null; cents: number }[];
    history: { status: DeclaratieStatus; at: string; by: string; reason?: string | null }[];
    receipt: { name: string; pages: string[] } | null;
}

interface Review {
    accounts: Account[];
    kostenplaatsen: Numbered[];
    subkostenplaatsen: Subkostenplaatsen | null;
    /** The vereniging is btw-plichtig on the date of the expense. */
    btw: boolean;
    /** The amount is at most € 100, where a simplified invoice will do. */
    simplified: boolean;
    vereniging: string;
    /** The percent of each tariff on the date of the expense, which the deductible btw is proposed from. */
    tarieven: { hoog: number | null; laag: number | null };
    /** The room of each kostenplaats in the budget of the boekjaar of the expense. */
    budgets: Budgets;
}

const DECLARATIES = '/declaraties';

/** The penningmeester sets the account, kind, kostenplaats, subkostenplaats and btw, and books it. */
function Approve({ id, total, review }: { id: number; total: number; review: Review }) {
    const t = useMessages();
    const d = t.declaraties;
    const [open, setOpen] = useState(false);
    const form = useForm({
        account: '',
        kind: 'aankoop' as Kind,
        kostenplaats: '',
        subkostenplaats: '',
        btw: '',
        btw_cents: null as number | null,
        invoice: false,
        reason: '',
    });
    const errors: Partial<Record<string, string>> = form.errors;
    const error = (field: string) => {
        const key = errors[field] ?? errors[`lines.0.${field}`];
        return key && validationMessage(t, key);
    };
    // Only btw deducted on an invoice leaves the cost; the server books the same split.
    const tariff = form.data.btw === 'hoog' || form.data.btw === 'laag' ? review.tarieven[form.data.btw] : null;
    const deducted = form.data.invoice && tariff !== null ? (form.data.btw_cents ?? btwIn(total, tariff)) : 0;

    return (
        <FormDialog
            open={open}
            onOpenChange={setOpen}
            trigger={
                <Button>
                    <CheckIcon data-icon="inline-start" />
                    <span className="sr-only sm:not-sr-only">{d.approve}</span>
                </Button>
            }
            title={d.approveTitle}
            submit={d.approveSubmit}
            onSubmit={() => {
                form.transform((data) => ({
                    ...data,
                    kostenplaats: data.kostenplaats || null,
                    subkostenplaats: data.subkostenplaats || null,
                    btw: data.btw || null,
                    btw_cents: data.btw ? data.btw_cents : null,
                    reason: data.reason || null,
                }));
                form.post(`${DECLARATIES}/${id}/goedkeuring`, {
                    preserveScroll: true,
                    onSuccess: () => setOpen(false),
                });
            }}
        >
            <AccountSearch
                name="account"
                label={t.newBooking.category}
                accounts={review.accounts}
                error={error('account') || error('date') || undefined}
                onAccount={(account) => form.setData('account', account ? String(account.value) : '')}
            />
            <Field>
                <FieldLabel id="approve-kind">{d.kind}</FieldLabel>
                <RadioGroup
                    aria-labelledby="approve-kind"
                    value={form.data.kind}
                    onValueChange={(value) =>
                        form.setData('kind', value === 'eigen_kosten' ? 'eigen_kosten' : 'aankoop')
                    }
                >
                    {(['aankoop', 'eigen_kosten'] as const).map((kind) => (
                        <Field key={kind} orientation="horizontal">
                            <RadioGroupItem value={kind} id={`approve-kind-${kind}`} />
                            <FieldLabel htmlFor={`approve-kind-${kind}`} className="font-normal">
                                {d.kinds[kind]}
                            </FieldLabel>
                        </Field>
                    ))}
                </RadioGroup>
            </Field>
            <NumberedSelect
                id="approve-kostenplaats"
                name="kostenplaats"
                label={t.common.kostenplaats}
                items={review.kostenplaatsen}
                optional
                onValue={(value) => form.setData((data) => ({ ...data, kostenplaats: value, subkostenplaats: '' }))}
            />
            {error('kostenplaats') && <FieldError>{error('kostenplaats')}</FieldError>}
            {review.subkostenplaatsen && form.data.kostenplaats && (
                <SubkostenplaatsSelect
                    key={form.data.kostenplaats}
                    id="approve-subkostenplaats"
                    name="subkostenplaats"
                    kostenplaats={form.data.kostenplaats}
                    subkostenplaatsen={review.subkostenplaatsen}
                    onValue={(value) => form.setData('subkostenplaats', value)}
                />
            )}
            {review.btw && (
                <>
                    <Field data-invalid={error('btw') ? true : undefined}>
                        <FieldLabel htmlFor="approve-btw">{d.btwTariff}</FieldLabel>
                        <NativeSelect
                            id="approve-btw"
                            value={form.data.btw}
                            onChange={(event) => form.setData('btw', event.currentTarget.value)}
                        >
                            <NativeSelectOption value="">{t.newBooking.btwCodes.geen}</NativeSelectOption>
                            <NativeSelectOption value="hoog">{t.newBooking.btwCodes.hoog}</NativeSelectOption>
                            <NativeSelectOption value="laag">{t.newBooking.btwCodes.laag}</NativeSelectOption>
                        </NativeSelect>
                        <FieldError>{error('btw')}</FieldError>
                    </Field>
                    {form.data.btw && (
                        <>
                            <AmountInput
                                label={t.newBooking.btwAmount}
                                required={false}
                                error={error('btw_cents')}
                                onCents={(cents) => form.setData('btw_cents', cents)}
                            />
                            <Alert>
                                <TriangleAlertIcon />
                                <AlertDescription>
                                    {review.simplified ? d.simplified : d.fullInvoice(review.vereniging)} {d.btwAsCost}
                                </AlertDescription>
                            </Alert>
                            <Field orientation="horizontal">
                                <Checkbox
                                    id="approve-invoice"
                                    checked={form.data.invoice}
                                    onCheckedChange={(checked) => form.setData('invoice', checked === true)}
                                />
                                <FieldLabel htmlFor="approve-invoice" className="font-normal">
                                    {d.invoice}
                                </FieldLabel>
                            </Field>
                            {errors.reason && (
                                <Field data-invalid>
                                    <FieldLabel htmlFor="approve-reason">{t.newBooking.btwReason}</FieldLabel>
                                    <Textarea
                                        id="approve-reason"
                                        maxLength={500}
                                        value={form.data.reason}
                                        aria-invalid
                                        onChange={(event) => form.setData('reason', event.currentTarget.value)}
                                    />
                                    <FieldError>{error('reason')}</FieldError>
                                </Field>
                            )}
                        </>
                    )}
                </>
            )}
            <BudgetNote
                budgets={review.budgets}
                kostenplaatsen={review.kostenplaatsen}
                added={[{ kostenplaats: form.data.kostenplaats, cents: total - deducted }]}
            />
        </FormDialog>
    );
}

/** The penningmeester rejects a declaratie with a reason. */
function Reject({ id }: { id: number }) {
    const t = useMessages();
    const d = t.declaraties;
    const [open, setOpen] = useState(false);
    const form = useForm({ reason: '' });
    const message = form.errors.reason && validationMessage(t, form.errors.reason);

    return (
        <FormDialog
            open={open}
            onOpenChange={setOpen}
            trigger={
                <Button variant="outline">
                    <XIcon data-icon="inline-start" />
                    <span className="sr-only sm:not-sr-only">{d.reject}</span>
                </Button>
            }
            title={d.rejectTitle}
            submit={d.reject}
            onSubmit={() =>
                form.post(`${DECLARATIES}/${id}/afwijzing`, { preserveScroll: true, onSuccess: () => setOpen(false) })
            }
        >
            <Field data-invalid={message ? true : undefined}>
                <FieldLabel htmlFor="reject-reason">{d.reason}</FieldLabel>
                <Textarea
                    id="reject-reason"
                    required
                    maxLength={500}
                    value={form.data.reason}
                    aria-invalid={message ? true : undefined}
                    onChange={(event) => form.setData('reason', event.currentTarget.value)}
                />
                <FieldError>{message}</FieldError>
            </Field>
        </FormDialog>
    );
}

/** Shows one declaratie: its status, lines and history beside the receipt, with the review actions when the server allows them. */
export default function DeclaratiePage({ review, declaratie }: { review: Review | null; declaratie: Declaratie }) {
    const t = useMessages();
    const d = t.declaraties;
    const { date, dateTime, money } = useFormat();
    const { receipt, iban } = declaratie;

    return (
        <Page
            title={d.title(declaratie.id)}
            crumbs={[{ label: t.navigation.declaraties, href: DECLARATIES }]}
            line={declaratie.description}
            action={
                review && (
                    <div className="flex flex-wrap gap-2">
                        <Approve id={declaratie.id} total={declaratie.total} review={review} />
                        <Reject id={declaratie.id} />
                    </div>
                )
            }
        >
            <div className="grid grid-cols-1 items-start gap-6 lg:grid-cols-[minmax(0,3fr)_minmax(0,2fr)]">
                <div className="flex flex-col gap-6">
                    {declaratie.lateReason && (
                        <Alert>
                            <TriangleAlertIcon />
                            <AlertTitle>{d.late}</AlertTitle>
                            <AlertDescription>
                                {d.reason}: {declaratie.lateReason}
                            </AlertDescription>
                        </Alert>
                    )}
                    {declaratie.newIban && (
                        <Alert>
                            <TriangleAlertIcon />
                            <AlertTitle>{d.newIban}</AlertTitle>
                            <AlertDescription>{d.newIbanLine}</AlertDescription>
                        </Alert>
                    )}
                    <dl className="grid gap-4 rounded-lg border p-4 sm:grid-cols-2">
                        <div>
                            <dt className="text-sm text-muted-foreground">{t.common.status}</dt>
                            <dd>
                                <StatusBadge status={declaratie.status} />
                            </dd>
                        </div>
                        <div>
                            <dt className="text-sm text-muted-foreground">{d.person}</dt>
                            <dd>{declaratie.by}</dd>
                        </div>
                        <div>
                            <dt className="text-sm text-muted-foreground">{d.date}</dt>
                            <dd className="tabular-nums">{date(declaratie.date)}</dd>
                        </div>
                        <div>
                            <dt className="text-sm text-muted-foreground">{d.amount}</dt>
                            <dd className="tabular-nums">{money(declaratie.total)}</dd>
                        </div>
                        {iban && (
                            <div>
                                <dt className="text-sm text-muted-foreground">{d.iban}</dt>
                                {'holder' in iban ? (
                                    <dd className="tabular-nums">
                                        {iban.shown}
                                        <div className="text-muted-foreground">{iban.holder}</div>
                                    </dd>
                                ) : (
                                    <dd className="tabular-nums">
                                        <span aria-hidden>{iban.shown}</span>
                                        <span className="sr-only">{d.ibanEnding(iban.end)}</span>
                                    </dd>
                                )}
                            </div>
                        )}
                        {declaratie.kind && (
                            <div>
                                <dt className="text-sm text-muted-foreground">{d.kind}</dt>
                                <dd>{d.kinds[declaratie.kind]}</dd>
                            </div>
                        )}
                    </dl>
                    {declaratie.lines.length > 0 && (
                        <div className="overflow-x-auto rounded-lg border">
                            <Table>
                                <TableCaption className="sr-only">{d.lines}</TableCaption>
                                <TableHeader className="bg-muted">
                                    <TableRow>
                                        <TableHead scope="col">{t.newBooking.category}</TableHead>
                                        <TableHead scope="col" className="hidden sm:table-cell">
                                            {t.common.kostenplaats}
                                        </TableHead>
                                        <TableHead scope="col" className="text-right">
                                            {t.common.amount}
                                        </TableHead>
                                    </TableRow>
                                </TableHeader>
                                <TableBody>
                                    {declaratie.lines.map((line) => (
                                        <TableRow key={`${line.category}-${line.kostenplaats}-${line.cents}`}>
                                            <TableCell className="whitespace-normal">
                                                {line.category}
                                                <div className="text-sm text-muted-foreground sm:hidden">
                                                    {line.kostenplaats}
                                                </div>
                                            </TableCell>
                                            <TableCell className="hidden sm:table-cell">{line.kostenplaats}</TableCell>
                                            <TableCell className="text-right tabular-nums">
                                                {money(line.cents)}
                                            </TableCell>
                                        </TableRow>
                                    ))}
                                </TableBody>
                                <TableFooter>
                                    <TableRow>
                                        <TableHead scope="row">{t.common.total}</TableHead>
                                        <TableCell className="hidden sm:table-cell" />
                                        <TableCell className="text-right tabular-nums">
                                            {money(declaratie.total)}
                                        </TableCell>
                                    </TableRow>
                                </TableFooter>
                            </Table>
                        </div>
                    )}
                    <section aria-labelledby="history" className="flex flex-col gap-3">
                        <h2 id="history" className="font-medium">
                            {d.history}
                        </h2>
                        <ol className="flex flex-col gap-3 border-l pl-4">
                            {declaratie.history.map((step) => (
                                <li key={`${step.status}-${step.at}`} className="flex flex-col gap-1">
                                    <span className="flex flex-wrap items-center gap-2">
                                        <StatusBadge status={step.status} />
                                        <span className="text-sm text-muted-foreground tabular-nums">
                                            {dateTime(step.at)} · {d.by(step.by)}
                                        </span>
                                    </span>
                                    {step.reason && (
                                        <span>
                                            {d.reason}: {step.reason}
                                        </span>
                                    )}
                                </li>
                            ))}
                        </ol>
                    </section>
                </div>
                <Card>
                    <CardHeader>
                        <CardTitle className="flex items-center justify-between gap-2">
                            {d.receipt}
                            {receipt && (
                                <Badge variant="outline" className="truncate font-normal">
                                    {receipt.name}
                                </Badge>
                            )}
                        </CardTitle>
                    </CardHeader>
                    <CardContent className="flex flex-col gap-4">
                        {receipt && receipt.pages.length > 0 ? (
                            receipt.pages.map((src, index) => (
                                <img
                                    key={src}
                                    src={src}
                                    alt={d.receiptPage(declaratie.description, index + 1)}
                                    className="w-full rounded-md border"
                                />
                            ))
                        ) : (
                            <Empty>
                                <EmptyHeader>
                                    <EmptyMedia variant="icon">
                                        <FileTextIcon />
                                    </EmptyMedia>
                                    <EmptyTitle>{receipt ? d.noPreview : d.noReceipt}</EmptyTitle>
                                </EmptyHeader>
                            </Empty>
                        )}
                    </CardContent>
                </Card>
            </div>
        </Page>
    );
}
