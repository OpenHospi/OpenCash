// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, router, usePage } from '@inertiajs/react';
import { PlusIcon, SettingsIcon, Trash2Icon, UserPenIcon } from 'lucide-react';
import { useState } from 'react';

import { AmountInput } from '@/components/AmountInput';
import { ExportMenu } from '@/components/export-menu';
import { FormDialog } from '@/components/form-dialog';
import { Page } from '@/components/page';
import { RowActions, type RowDialog, rowActionsCell } from '@/components/row-actions';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Field, FieldDescription, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Progress } from '@/components/ui/progress';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs';
import {
    type Kind,
    LimitBadges,
    LimitNotes,
    type Limits,
    REGISTER,
    type Status,
    StatusBadge,
    sources,
    useMonths,
} from '@/components/vrijwilligersregeling';
import { useFormat, useMessages, validationMessage } from '@/lang';
import type { Messages } from '@/lang/nl';
import { useForm } from '@/lib/form';
import { parseMinutes } from '@/money';

type Grond = keyof Messages['personen']['gronden'];

interface Payment {
    id: number;
    recipient: string | null;
    ontvanger: number;
    date: string;
    cents: number;
    firstMonth: string;
    lastMonth: string;
    kind: Kind;
    minutes: number | null;
    counted: boolean;
}

interface Person {
    id: number;
    name: string;
    adult: boolean;
    total: number;
    percent: number | null;
    status: Status;
}

interface UbdRow {
    id: number;
    name: string;
    cents: number;
    address: string | null;
    birthDate: string | null;
}

interface Choice {
    value: string;
    label: string;
}

interface Props {
    canEdit: boolean;
    year: number;
    years: number[];
    limits: Limits;
    regeling: { grond: Grond | null; inhoudingsplichtig: boolean };
    notEligible: boolean;
    people: Person[];
    payments: Payment[];
    ubd: UbdRow[] | null;
    members: Choice[];
    ontvangers: Choice[];
}

/**
 * Shows the register of payments to people of one calendar year, the year overview per person against the
 * limits of the vrijwilligersregeling and, for an inhoudingsplichtige vereniging, the overview of
 * uitbetalingen aan derden. The server counts every figure; the page only shows them.
 */
export default function Index({
    canEdit,
    year,
    years,
    limits,
    regeling,
    notEligible,
    people,
    payments,
    ubd,
    members,
    ontvangers,
}: Props) {
    const t = useMessages();
    const p = t.personen;
    const { date, money } = useFormat();
    const months = useMonths();
    const [tab, setTab] = useState<'jaar' | 'register' | 'ubd'>('jaar');
    const source = sources(limits);

    return (
        <Page
            title={t.navigation.betalingenAanPersonen}
            crumbs={[{ label: t.navigation.declaraties, href: '/declaraties' }]}
            action={
                <>
                    <ExportMenu href={`${REGISTER}?jaar=${year}&overzicht=${tab}`} />
                    {canEdit && <Record members={members} ontvangers={ontvangers} />}
                </>
            }
            filters={
                <>
                    <Field orientation="horizontal" className="w-auto">
                        <FieldLabel htmlFor="jaar" className="flex-none">
                            {p.calendarYear}
                        </FieldLabel>
                        <Select
                            items={years.map((value) => ({ value: String(value), label: String(value) }))}
                            value={String(year)}
                            onValueChange={(value: string | null) => value && router.get(REGISTER, { jaar: value })}
                        >
                            <SelectTrigger id="jaar" className="w-28">
                                <SelectValue />
                            </SelectTrigger>
                            <SelectContent>
                                {years.map((value) => (
                                    <SelectItem key={value} value={String(value)}>
                                        {value}
                                    </SelectItem>
                                ))}
                            </SelectContent>
                        </Select>
                    </Field>
                    <Regeling year={year} regeling={regeling} canEdit={canEdit} />
                </>
            }
        >
            <LimitNotes year={year} limits={limits} notEligible={notEligible} />
            <Tabs value={tab} onValueChange={(value) => setTab(value as typeof tab)}>
                <TabsList>
                    <TabsTrigger value="jaar">{p.year}</TabsTrigger>
                    <TabsTrigger value="register">{p.register}</TabsTrigger>
                    {ubd && <TabsTrigger value="ubd">{p.ubd}</TabsTrigger>}
                </TabsList>
                <TabsContent value="jaar" className="flex flex-col gap-3 pt-2">
                    <LimitBadges year={year} limits={limits} />
                    {people.length === 0 ? (
                        <p className="text-sm text-muted-foreground">{p.none}</p>
                    ) : (
                        <div className="overflow-x-auto rounded-lg border">
                            <Table>
                                <TableCaption>{source && p.sourceOf(source)}</TableCaption>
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
                                        <TableRow key={person.id}>
                                            <TableHead scope="row" className="font-normal whitespace-normal">
                                                <Link
                                                    href={`${REGISTER}/personen/${person.id}?jaar=${year}`}
                                                    className="underline-offset-4 hover:underline"
                                                >
                                                    {person.name}
                                                </Link>
                                            </TableHead>
                                            <TableCell className="hidden sm:table-cell">
                                                {person.adult ? t.common.yes : t.common.no}
                                            </TableCell>
                                            <TableCell className="text-right tabular-nums">
                                                {money(person.total)}
                                            </TableCell>
                                            <TableCell>
                                                <div className="flex flex-col gap-1">
                                                    <StatusBadge status={person.status} />
                                                    {person.percent !== null && (
                                                        <Progress
                                                            value={Math.min(person.percent, 100)}
                                                            aria-label={`${person.percent}%`}
                                                        />
                                                    )}
                                                </div>
                                            </TableCell>
                                        </TableRow>
                                    ))}
                                </TableBody>
                            </Table>
                        </div>
                    )}
                </TabsContent>
                <TabsContent value="register" className="pt-2">
                    {payments.length === 0 ? (
                        <p className="text-sm text-muted-foreground">{p.none}</p>
                    ) : (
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
                                        {canEdit && (
                                            <TableHead scope="col" className={rowActionsCell}>
                                                <span className="sr-only">{t.common.actions}</span>
                                            </TableHead>
                                        )}
                                    </TableRow>
                                </TableHeader>
                                <TableBody>
                                    {payments.map((payment) => (
                                        <TableRow key={payment.id}>
                                            <TableCell className="whitespace-normal">{payment.recipient}</TableCell>
                                            <TableCell className="tabular-nums">{date(payment.date)}</TableCell>
                                            <TableCell className="hidden md:table-cell">
                                                {p.kinds[payment.kind]}
                                            </TableCell>
                                            <TableCell className="hidden lg:table-cell">
                                                {months(payment.firstMonth, payment.lastMonth)}
                                            </TableCell>
                                            <TableCell className="text-right tabular-nums">
                                                {money(payment.cents)}
                                            </TableCell>
                                            <TableCell className="hidden sm:table-cell">
                                                {payment.counted ? t.common.yes : t.common.no}
                                            </TableCell>
                                            {canEdit && (
                                                <TableCell className={rowActionsCell}>
                                                    <RowActions
                                                        name={payment.recipient ?? ''}
                                                        actions={[
                                                            {
                                                                label: p.remove,
                                                                icon: Trash2Icon,
                                                                destructive: true,
                                                                dialog: (dialog) => (
                                                                    <Remove {...dialog} payment={payment} />
                                                                ),
                                                            },
                                                        ]}
                                                    />
                                                </TableCell>
                                            )}
                                        </TableRow>
                                    ))}
                                </TableBody>
                            </Table>
                        </div>
                    )}
                </TabsContent>
                {ubd && (
                    <TabsContent value="ubd" className="flex flex-col gap-3 pt-2">
                        <p className="text-sm text-muted-foreground">{p.ubdLine}</p>
                        {ubd.length === 0 ? (
                            <p className="text-sm text-muted-foreground">{p.noUbd}</p>
                        ) : (
                            <div className="overflow-x-auto rounded-lg border">
                                <Table>
                                    <TableCaption className="sr-only">{p.ubdCaption(year)}</TableCaption>
                                    <TableHeader className="bg-muted">
                                        <TableRow>
                                            <TableHead scope="col">{p.recipient}</TableHead>
                                            <TableHead scope="col" className="hidden md:table-cell">
                                                {p.address}
                                            </TableHead>
                                            <TableHead scope="col" className="hidden sm:table-cell">
                                                {p.birthDate}
                                            </TableHead>
                                            <TableHead scope="col" className="text-right">
                                                {t.common.amount}
                                            </TableHead>
                                            {canEdit && (
                                                <TableHead scope="col" className={rowActionsCell}>
                                                    <span className="sr-only">{t.common.actions}</span>
                                                </TableHead>
                                            )}
                                        </TableRow>
                                    </TableHeader>
                                    <TableBody>
                                        {ubd.map((row) => (
                                            <TableRow key={row.id}>
                                                <TableCell className="whitespace-normal">{row.name}</TableCell>
                                                <TableCell className="hidden whitespace-normal md:table-cell">
                                                    {row.address ?? (
                                                        <span className="text-muted-foreground">{p.missing}</span>
                                                    )}
                                                </TableCell>
                                                <TableCell className="hidden tabular-nums sm:table-cell">
                                                    {row.birthDate ? (
                                                        date(row.birthDate)
                                                    ) : (
                                                        <span className="text-muted-foreground">{p.missing}</span>
                                                    )}
                                                </TableCell>
                                                <TableCell className="text-right tabular-nums">
                                                    {money(row.cents)}
                                                </TableCell>
                                                {canEdit && (
                                                    <TableCell className={rowActionsCell}>
                                                        <RowActions
                                                            name={row.name}
                                                            actions={[
                                                                {
                                                                    label: p.details,
                                                                    icon: UserPenIcon,
                                                                    dialog: (dialog) => (
                                                                        <Details {...dialog} year={year} row={row} />
                                                                    ),
                                                                },
                                                            ]}
                                                        />
                                                    </TableCell>
                                                )}
                                            </TableRow>
                                        ))}
                                    </TableBody>
                                </Table>
                            </div>
                        )}
                    </TabsContent>
                )}
            </Tabs>
        </Page>
    );
}

interface RecordForm {
    who: 'member' | 'known' | 'name';
    member: string;
    ontvanger: string;
    name: string;
    kind: Kind;
    date: string;
    cents: number | null;
    first_month: string;
    last_month: string;
    hours: string;
}

/** Records a payment to a member, to someone paid before or to a new name. */
function Record({ members, ontvangers }: { members: Choice[]; ontvangers: Choice[] }) {
    const t = useMessages();
    const p = t.personen;
    const { locale } = usePage().props;
    const [open, setOpen] = useState(false);
    const form = useForm<RecordForm>({
        who: 'member',
        member: '',
        ontvanger: '',
        name: '',
        kind: 'vrijwilligersvergoeding',
        date: '',
        cents: null,
        first_month: '',
        last_month: '',
        hours: '',
    });
    const errors: Partial<Record<string, string>> = form.errors;
    const error = (field: string) => errors[field] && validationMessage(t, errors[field]);
    const hoursError = error('hours') || error('minutes');
    const kinds = (Object.keys(p.kinds) as Kind[]).map((value) => ({ value, label: p.kinds[value] }));
    const whos = [
        { value: 'member', label: p.member },
        ...(ontvangers.length > 0 ? [{ value: 'known', label: p.known }] : []),
        { value: 'name', label: p.otherPerson },
    ];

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
                    {p.add}
                </Button>
            }
            title={p.add}
            submit={t.common.save}
            disabled={form.processing}
            onSubmit={() => {
                const minutes = parseMinutes(form.data.hours, locale);
                if (form.data.hours.trim() !== '' && minutes === null) {
                    form.setError('hours', 'minutes');
                    return;
                }
                form.transform((data) => {
                    return {
                        member: data.who === 'member' ? Number(data.member) || null : null,
                        ontvanger: data.who === 'known' ? Number(data.ontvanger) || null : null,
                        name: data.who === 'name' ? data.name : null,
                        kind: data.kind,
                        date: data.date,
                        cents: data.cents,
                        first_month: data.first_month && `${data.first_month}-01`,
                        last_month:
                            (data.last_month || data.first_month) && `${data.last_month || data.first_month}-01`,
                        minutes,
                    };
                });
                form.post(REGISTER, { preserveScroll: true, onSuccess: () => setOpen(false) });
            }}
        >
            <Field>
                <FieldLabel htmlFor="payment-who">{p.recipient}</FieldLabel>
                <Select
                    items={whos}
                    value={form.data.who}
                    onValueChange={(value) => value && form.setData('who', value as RecordForm['who'])}
                >
                    <SelectTrigger id="payment-who" className="w-full">
                        <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                        {whos.map((who) => (
                            <SelectItem key={who.value} value={who.value}>
                                {who.label}
                            </SelectItem>
                        ))}
                    </SelectContent>
                </Select>
            </Field>
            {form.data.who === 'name' ? (
                <Field data-invalid={error('name') || error('ontvanger') ? true : undefined}>
                    <FieldLabel htmlFor="payment-name">{p.newName}</FieldLabel>
                    <Input
                        id="payment-name"
                        required
                        maxLength={100}
                        autoComplete="off"
                        value={form.data.name}
                        onChange={(event) => form.setData('name', event.currentTarget.value)}
                    />
                    <FieldError>{error('name') || error('ontvanger')}</FieldError>
                </Field>
            ) : (
                <ChoiceField
                    id={`payment-${form.data.who}`}
                    label={form.data.who === 'member' ? p.member : p.known}
                    items={form.data.who === 'member' ? members : ontvangers}
                    value={form.data.who === 'member' ? form.data.member : form.data.ontvanger}
                    error={error(form.data.who === 'member' ? 'member' : 'ontvanger') || error('ontvanger')}
                    onValue={(value) => form.setData(form.data.who === 'member' ? 'member' : 'ontvanger', value)}
                />
            )}
            <Field>
                <FieldLabel htmlFor="payment-kind">{p.kind}</FieldLabel>
                <Select
                    items={kinds}
                    value={form.data.kind}
                    onValueChange={(value) => value && form.setData('kind', value as Kind)}
                >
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
                {form.data.kind === 'natura' && <FieldDescription>{p.naturaHint}</FieldDescription>}
            </Field>
            <Field data-invalid={error('date') ? true : undefined}>
                <FieldLabel htmlFor="payment-date">{t.common.date}</FieldLabel>
                <Input
                    id="payment-date"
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
                required
                onCents={(cents) => form.setData('cents', cents)}
            />
            <div className="grid grid-cols-2 gap-3">
                <Field data-invalid={error('first_month') ? true : undefined}>
                    <FieldLabel htmlFor="payment-first">{p.firstMonth}</FieldLabel>
                    <Input
                        id="payment-first"
                        type="month"
                        required
                        value={form.data.first_month}
                        onChange={(event) => form.setData('first_month', event.currentTarget.value)}
                    />
                    <FieldError>{error('first_month')}</FieldError>
                </Field>
                <Field data-invalid={error('last_month') ? true : undefined}>
                    <FieldLabel htmlFor="payment-last">{p.lastMonth}</FieldLabel>
                    <Input
                        id="payment-last"
                        type="month"
                        value={form.data.last_month}
                        min={form.data.first_month || undefined}
                        onChange={(event) => form.setData('last_month', event.currentTarget.value)}
                    />
                    <FieldError>{error('last_month')}</FieldError>
                </Field>
            </div>
            <Field data-invalid={hoursError ? true : undefined}>
                <FieldLabel htmlFor="payment-hours">{p.hours}</FieldLabel>
                <Input
                    id="payment-hours"
                    inputMode="decimal"
                    className="max-w-24"
                    value={form.data.hours}
                    onChange={(event) => form.setData('hours', event.currentTarget.value)}
                    aria-invalid={hoursError ? true : undefined}
                    aria-describedby={hoursError ? 'payment-hours-error' : undefined}
                />
                <FieldError id="payment-hours-error">{hoursError}</FieldError>
            </Field>
        </FormDialog>
    );
}

/** Picks one of a list of people by id. */
function ChoiceField({
    id,
    label,
    items,
    value,
    error,
    onValue,
}: {
    id: string;
    label: string;
    items: Choice[];
    value: string;
    error?: string;
    onValue: (value: string) => void;
}) {
    return (
        <Field data-invalid={error ? true : undefined}>
            <FieldLabel htmlFor={id}>{label}</FieldLabel>
            <Select items={items} value={value} onValueChange={(next: string | null) => next && onValue(next)}>
                <SelectTrigger id={id} className="w-full" aria-invalid={error ? true : undefined}>
                    <SelectValue />
                </SelectTrigger>
                <SelectContent>
                    {items.map((item) => (
                        <SelectItem key={item.value} value={item.value}>
                            {item.label}
                        </SelectItem>
                    ))}
                </SelectContent>
            </Select>
            <FieldError>{error}</FieldError>
        </Field>
    );
}

/** Shows the vereniging's ground for the regeling this year and, for whoever books, changes it. */
function Regeling({ year, regeling, canEdit }: { year: number; regeling: Props['regeling']; canEdit: boolean }) {
    const t = useMessages();
    const p = t.personen;
    const [open, setOpen] = useState(false);
    const form = useForm({ grond: regeling.grond ?? '', inhoudingsplichtig: regeling.inhoudingsplichtig });
    const gronden = (Object.keys(p.gronden) as Grond[]).map((value) => ({ value, label: p.gronden[value] }));
    const label = regeling.grond ? p.gronden[regeling.grond] : p.grondUnset;

    if (!canEdit) {
        return (
            <Badge variant="outline">
                {p.settings(year)}: {label}
            </Badge>
        );
    }
    return (
        <FormDialog
            open={open}
            onOpenChange={(next) => {
                setOpen(next);
                if (!next) form.reset();
            }}
            trigger={
                <Button variant="outline">
                    <SettingsIcon data-icon="inline-start" />
                    {p.settings(year)}
                </Button>
            }
            title={p.settings(year)}
            submit={t.common.save}
            disabled={form.processing}
            onSubmit={() => {
                form.transform((data) => ({ ...data, year, grond: data.grond || null }));
                form.put(`${REGISTER}/jaar`, { preserveScroll: true, onSuccess: () => setOpen(false) });
            }}
        >
            <Field>
                <FieldLabel htmlFor="regeling-grond">{p.grond}</FieldLabel>
                <Select
                    items={gronden}
                    value={form.data.grond || null}
                    onValueChange={(value: string | null) => value && form.setData('grond', value)}
                >
                    <SelectTrigger id="regeling-grond" className="w-full">
                        <SelectValue placeholder={p.grondUnset} />
                    </SelectTrigger>
                    <SelectContent>
                        {gronden.map((grond) => (
                            <SelectItem key={grond.value} value={grond.value}>
                                {grond.label}
                            </SelectItem>
                        ))}
                    </SelectContent>
                </Select>
            </Field>
            <Field orientation="horizontal">
                <Checkbox
                    id="regeling-inhoudingsplichtig"
                    checked={form.data.inhoudingsplichtig}
                    onCheckedChange={(checked) => form.setData('inhoudingsplichtig', checked === true)}
                />
                <FieldLabel htmlFor="regeling-inhoudingsplichtig" className="font-normal">
                    {p.inhoudingsplichtig}
                </FieldLabel>
            </Field>
        </FormDialog>
    );
}

/** Records the address and date of birth of a person the overview of uitbetalingen aan derden names. */
function Details({ year, row, ...dialog }: RowDialog & { year: number; row: UbdRow }) {
    const t = useMessages();
    const p = t.personen;
    const form = useForm({ address: row.address ?? '', birth_date: row.birthDate ?? '' });
    const errors: Partial<Record<string, string>> = form.errors;
    const error = (field: string) => errors[field] && validationMessage(t, errors[field]);

    return (
        <FormDialog
            {...dialog}
            title={p.detailsFor(row.name)}
            submit={t.common.save}
            disabled={form.processing}
            onSubmit={() => {
                form.transform((data) => ({ ...data, year }));
                form.put(`${REGISTER}/personen/${row.id}/gegevens`, {
                    preserveScroll: true,
                    onSuccess: () => dialog.onOpenChange(false),
                });
            }}
        >
            <Field data-invalid={error('address') ? true : undefined}>
                <FieldLabel htmlFor="ubd-address">{p.address}</FieldLabel>
                <Input
                    id="ubd-address"
                    required
                    maxLength={300}
                    autoComplete="off"
                    value={form.data.address}
                    onChange={(event) => form.setData('address', event.currentTarget.value)}
                />
                <FieldError>{error('address')}</FieldError>
            </Field>
            <Field data-invalid={error('birth_date') ? true : undefined}>
                <FieldLabel htmlFor="ubd-birth">{p.birthDate}</FieldLabel>
                <Input
                    id="ubd-birth"
                    type="date"
                    required
                    value={form.data.birth_date}
                    onChange={(event) => form.setData('birth_date', event.currentTarget.value)}
                />
                <FieldError>{error('birth_date')}</FieldError>
            </Field>
        </FormDialog>
    );
}

/** Asks before a payment recorded in error leaves the register. */
function Remove({ payment, ...dialog }: RowDialog & { payment: Payment }) {
    const p = useMessages().personen;
    const [busy, setBusy] = useState(false);

    return (
        <FormDialog
            {...dialog}
            title={p.removeConfirm(payment.recipient ?? '')}
            submit={p.remove}
            disabled={busy}
            onSubmit={() =>
                router.delete(`${REGISTER}/${payment.id}`, {
                    preserveScroll: true,
                    onStart: () => setBusy(true),
                    onFinish: () => setBusy(false),
                    onSuccess: () => dialog.onOpenChange(false),
                })
            }
        >
            {null}
        </FormDialog>
    );
}
