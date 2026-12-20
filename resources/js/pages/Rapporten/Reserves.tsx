// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { ArrowRightLeftIcon, ChevronRightIcon, CircleAlertIcon, ClockIcon, PencilIcon } from 'lucide-react';

import { AmountInput } from '@/components/AmountInput';
import { DatePicker } from '@/components/DatePicker';
import { FormDialog } from '@/components/form-dialog';
import { type Numbered, NumberedSelect } from '@/components/numbered-select';
import { Page } from '@/components/page';
import { type RowAction, type RowDialog, RowActions, rowActionsCell } from '@/components/row-actions';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from '@/components/ui/collapsible';
import { Field, FieldError, FieldLabel, FieldLegend, FieldSet } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { RadioGroup, RadioGroupItem } from '@/components/ui/radio-group';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { Textarea } from '@/components/ui/textarea';
import { useFormat, useMessages, validationMessage } from '@/lang';
import { useForm } from '@/lib/form';

type DecidedBy = 'alv' | 'bestuur';

/** One boekjaar of a reserve; `moved` is what transfers between reserves moved in, negative out. */
interface Movement {
    year: string;
    open: boolean;
    begin: number;
    added: number;
    withdrawn: number;
    moved: number;
    end: number;
}

interface Reserve {
    account: number;
    number: string;
    name: string;
    general: boolean;
    decided: { purpose: string; by: DecidedBy; on: string; kostenplaats: string | null } | null;
    balance: number;
    unusedSince: string | null;
    floor: { cents: number; below: boolean } | null;
    movements: Movement[];
}

/** A release or a redesignation, booked on the date the ALV or the bestuur decided it. */
interface Transfer {
    id: number;
    kind: 'vrijval' | 'herbestemming';
    from: string | null;
    to: string | null;
    cents: number;
    date: string;
    by: DecidedBy;
    reason: string;
}

interface Props {
    reserves: Reserve[];
    transfers: Transfer[];
    kostenplaatsen: Numbered[];
    today: string;
    canEdit: boolean;
}

const BASE = '/rapporten/reserves';

/** Shows every reserve with the decision behind it and its movement per boekjaar, and the transfers between them. */
export default function Reserves({ reserves, transfers, kostenplaatsen, today, canEdit }: Props) {
    const t = useMessages();
    const r = t.reserves;
    const { date, money } = useFormat();

    const actions = (reserve: Reserve): RowAction[] => [
        {
            label: r.set,
            icon: PencilIcon,
            dialog: (dialog: RowDialog) => (
                <Details reserve={reserve} kostenplaatsen={kostenplaatsen} today={today} dialog={dialog} />
            ),
        },
        ...(reserve.general
            ? []
            : [
                  {
                      label: r.release,
                      icon: ArrowRightLeftIcon,
                      disabled: reserve.balance <= 0,
                      dialog: (dialog: RowDialog) => (
                          <Redesignate
                              reserve={reserve}
                              targets={reserves.filter((other) => other.account !== reserve.account)}
                              today={today}
                              dialog={dialog}
                          />
                      ),
                  },
              ]),
    ];

    return (
        <Page title={t.navigation.reserves} crumbs={[{ label: t.navigation.rapporten }]}>
            <div className="overflow-x-auto rounded-lg border">
                <Table>
                    <TableCaption className="sr-only">{t.navigation.reserves}</TableCaption>
                    <TableHeader className="bg-muted">
                        <TableRow>
                            <TableHead scope="col">{r.reserve}</TableHead>
                            <TableHead scope="col" className="hidden lg:table-cell">
                                {r.purpose}
                            </TableHead>
                            <TableHead scope="col" className="text-right">
                                {r.balance}
                            </TableHead>
                            {canEdit && (
                                <TableHead scope="col" className="w-12">
                                    <span className="sr-only">{t.common.actions}</span>
                                </TableHead>
                            )}
                        </TableRow>
                    </TableHeader>
                    {reserves.map((reserve) => (
                        <ReserveRow
                            key={reserve.account}
                            reserve={reserve}
                            columns={canEdit ? 4 : 3}
                            actions={canEdit ? actions(reserve) : null}
                        />
                    ))}
                </Table>
            </div>
            {transfers.length > 0 && (
                <section aria-labelledby="transfers" className="flex flex-col gap-3">
                    <h2 id="transfers" className="font-medium">
                        {r.transfers}
                    </h2>
                    <div className="overflow-x-auto rounded-lg border">
                        <Table aria-labelledby="transfers">
                            <TableHeader className="bg-muted">
                                <TableRow>
                                    <TableHead scope="col" className="hidden sm:table-cell">
                                        {t.common.date}
                                    </TableHead>
                                    <TableHead scope="col">{r.from}</TableHead>
                                    <TableHead scope="col">{r.target}</TableHead>
                                    <TableHead scope="col" className="hidden md:table-cell">
                                        {r.reason}
                                    </TableHead>
                                    <TableHead scope="col" className="hidden sm:table-cell">
                                        {r.decidedBy}
                                    </TableHead>
                                    <TableHead scope="col" className="text-right">
                                        {t.common.amount}
                                    </TableHead>
                                </TableRow>
                            </TableHeader>
                            <TableBody>
                                {transfers.map((move) => (
                                    <TableRow key={move.id}>
                                        <TableCell className="hidden tabular-nums sm:table-cell">
                                            {date(move.date)}
                                        </TableCell>
                                        <TableHead scope="row" className="font-normal whitespace-normal">
                                            {move.from}
                                            <span className="block text-xs text-muted-foreground tabular-nums sm:hidden">
                                                {date(move.date)}
                                            </span>
                                        </TableHead>
                                        <TableCell className="whitespace-normal">
                                            {move.to}{' '}
                                            <Badge variant="outline" className="h-auto whitespace-normal">
                                                {r.kind[move.kind]}
                                            </Badge>
                                        </TableCell>
                                        <TableCell className="hidden whitespace-normal md:table-cell">
                                            {move.reason}
                                        </TableCell>
                                        <TableCell className="hidden sm:table-cell">{r.by[move.by]}</TableCell>
                                        <TableCell className="text-right tabular-nums">{money(move.cents)}</TableCell>
                                    </TableRow>
                                ))}
                            </TableBody>
                        </Table>
                    </div>
                </section>
            )}
        </Page>
    );
}

/** One reserve with its balance and decision, which opens to its movement per boekjaar. */
function ReserveRow({ reserve, columns, actions }: { reserve: Reserve; columns: number; actions: RowAction[] | null }) {
    const t = useMessages();
    const r = t.reserves;
    const { date, money, signed } = useFormat();

    return (
        <Collapsible render={<TableBody />}>
            <TableRow>
                <TableHead scope="row" className="font-normal whitespace-normal">
                    <div className="flex items-center gap-1">
                        <CollapsibleTrigger
                            render={
                                <Button
                                    variant="ghost"
                                    size="icon-sm"
                                    aria-label={r.movement(reserve.name)}
                                    className="group/trigger"
                                />
                            }
                        >
                            <ChevronRightIcon className="transition-transform group-data-panel-open/trigger:rotate-90" />
                        </CollapsibleTrigger>
                        <div className="flex min-w-0 flex-col">
                            <span className="flex flex-wrap items-center gap-2">
                                <span>
                                    <span className="text-muted-foreground tabular-nums">{reserve.number}</span>{' '}
                                    {reserve.name}
                                </span>
                                {reserve.unusedSince && (
                                    <Badge variant="outline" className="h-auto whitespace-normal">
                                        <ClockIcon data-icon="inline-start" />
                                        {r.unused(reserve.unusedSince)}
                                    </Badge>
                                )}
                                {reserve.floor && (
                                    <Badge variant="outline" className="h-auto whitespace-normal">
                                        {reserve.floor.below && <CircleAlertIcon data-icon="inline-start" />}
                                        {reserve.floor.below
                                            ? r.below(money(reserve.floor.cents))
                                            : r.floor(money(reserve.floor.cents))}
                                    </Badge>
                                )}
                            </span>
                            <span className="text-xs text-muted-foreground">
                                {reserve.decided
                                    ? r.decision(r.by[reserve.decided.by], date(reserve.decided.on))
                                    : r.notSet}
                            </span>
                        </div>
                    </div>
                </TableHead>
                <TableCell className="hidden whitespace-normal lg:table-cell">
                    {reserve.decided?.purpose ?? ''}
                </TableCell>
                <TableCell className="text-right tabular-nums">{money(reserve.balance)}</TableCell>
                {actions && (
                    <TableCell className={rowActionsCell}>
                        <RowActions name={reserve.name} actions={actions} />
                    </TableCell>
                )}
            </TableRow>
            <CollapsibleContent render={<TableRow />}>
                <TableCell colSpan={columns} className="bg-muted/50 py-3 pl-11">
                    <Table>
                        <TableCaption className="sr-only">{r.movement(reserve.name)}</TableCaption>
                        <TableHeader>
                            <TableRow>
                                <TableHead scope="col">{r.year}</TableHead>
                                <TableHead scope="col" className="hidden text-right sm:table-cell">
                                    {r.begin}
                                </TableHead>
                                <TableHead scope="col" className="hidden text-right md:table-cell">
                                    {r.added}
                                </TableHead>
                                <TableHead scope="col" className="hidden text-right md:table-cell">
                                    {r.withdrawn}
                                </TableHead>
                                <TableHead scope="col" className="hidden text-right md:table-cell">
                                    {r.moved}
                                </TableHead>
                                <TableHead scope="col" className="text-right">
                                    {r.end}
                                </TableHead>
                            </TableRow>
                        </TableHeader>
                        <TableBody>
                            {reserve.movements.map((row) => (
                                <TableRow key={row.year}>
                                    <TableHead scope="row" className="font-normal tabular-nums">
                                        <span className="flex items-center gap-2">
                                            {row.year}
                                            {row.open && <Badge variant="outline">{r.openYear}</Badge>}
                                        </span>
                                    </TableHead>
                                    <TableCell className="hidden text-right tabular-nums sm:table-cell">
                                        {money(row.begin)}
                                    </TableCell>
                                    <TableCell className="hidden text-right tabular-nums md:table-cell">
                                        {money(row.added)}
                                    </TableCell>
                                    <TableCell className="hidden text-right tabular-nums md:table-cell">
                                        {money(row.withdrawn)}
                                    </TableCell>
                                    <TableCell className="hidden text-right tabular-nums md:table-cell">
                                        {signed(row.moved)}
                                    </TableCell>
                                    <TableCell className="text-right tabular-nums">{money(row.end)}</TableCell>
                                </TableRow>
                            ))}
                        </TableBody>
                    </Table>
                </TableCell>
            </CollapsibleContent>
        </Collapsible>
    );
}

/** Who decided, as two radio buttons. */
function DecidedByField({ id, value, onValue }: { id: string; value: DecidedBy; onValue: (by: DecidedBy) => void }) {
    const r = useMessages().reserves;

    return (
        <FieldSet>
            <FieldLegend variant="label">{r.decidedBy}</FieldLegend>
            <RadioGroup value={value} onValueChange={(by) => onValue(by as DecidedBy)} className="flex gap-4">
                {(['alv', 'bestuur'] as const).map((by) => (
                    <Field key={by} orientation="horizontal" className="w-auto">
                        <RadioGroupItem value={by} id={`${id}-${by}`} />
                        <FieldLabel htmlFor={`${id}-${by}`} className="font-normal">
                            {r.by[by]}
                        </FieldLabel>
                    </Field>
                ))}
            </RadioGroup>
        </FieldSet>
    );
}

/** Records the purpose of a reserve, who decided it when and, for a bestemmingsreserve, the kostenplaats of its costs. */
function Details({
    reserve,
    kostenplaatsen,
    today,
    dialog,
}: {
    reserve: Reserve;
    kostenplaatsen: Numbered[];
    today: string;
    dialog: RowDialog;
}) {
    const t = useMessages();
    const r = t.reserves;
    const decided = reserve.decided;
    const form = useForm({
        purpose: decided?.purpose ?? '',
        decided_by: decided?.by ?? ('alv' as DecidedBy),
        decided_on: decided?.on ?? today,
        kostenplaats: decided?.kostenplaats ?? '',
    });
    const error = (field: keyof typeof form.data) => form.errors[field] && validationMessage(t, form.errors[field]);
    const id = `reserve-${reserve.account}`;

    return (
        <FormDialog
            {...dialog}
            title={r.setTitle(reserve.name)}
            submit={t.common.save}
            onSubmit={() => {
                form.transform((data) => ({ ...data, kostenplaats: data.kostenplaats || null }));
                form.put(`${BASE}/${reserve.account}`, {
                    preserveScroll: true,
                    onSuccess: () => dialog.onOpenChange(false),
                });
            }}
        >
            <Field data-invalid={error('purpose') ? true : undefined}>
                <FieldLabel htmlFor={`${id}-purpose`}>{r.purpose}</FieldLabel>
                <Textarea
                    id={`${id}-purpose`}
                    value={form.data.purpose}
                    required
                    maxLength={500}
                    aria-invalid={error('purpose') ? true : undefined}
                    onChange={(event) => form.setData('purpose', event.currentTarget.value)}
                />
                <FieldError>{error('purpose')}</FieldError>
            </Field>
            <DecidedByField
                id={`${id}-by`}
                value={form.data.decided_by}
                onValue={(by) => form.setData('decided_by', by)}
            />
            <DatePicker
                name="decided_on"
                label={r.decidedOn}
                defaultValue={form.data.decided_on}
                error={error('decided_on') || undefined}
                onValue={(value) => form.setData('decided_on', value)}
            />
            {!reserve.general && (
                <>
                    <NumberedSelect
                        id={`${id}-kostenplaats`}
                        name="kostenplaats"
                        label={r.kostenplaats}
                        items={kostenplaatsen}
                        defaultValue={decided?.kostenplaats}
                        optional
                        onValue={(value) => form.setData('kostenplaats', value)}
                    />
                    {error('kostenplaats') && <FieldError>{error('kostenplaats')}</FieldError>}
                </>
            )}
        </FormDialog>
    );
}

const NEW = 'nieuw';

/**
 * Releases a bestemmingsreserve or gives it another purpose: a transfer to the algemene reserve, to
 * another reserve or to a new bestemmingsreserve, booked on the decision date outside the result.
 */
function Redesignate({
    reserve,
    targets,
    today,
    dialog,
}: {
    reserve: Reserve;
    targets: Reserve[];
    today: string;
    dialog: RowDialog;
}) {
    const t = useMessages();
    const r = t.reserves;
    const { money } = useFormat();
    const form = useForm({
        to: String(targets.find((target) => target.general)?.account ?? targets[0]?.account ?? NEW),
        number: '',
        name: '',
        purpose: '',
        cents: reserve.balance as number | null,
        reason: '',
        decided_by: 'alv' as DecidedBy,
        decided_on: today,
    });
    const error = (field: keyof typeof form.data) => form.errors[field] && validationMessage(t, form.errors[field]);
    const id = `transfer-${reserve.account}`;
    const items = [
        ...targets.map((target) => ({ value: String(target.account), label: `${target.number} ${target.name}` })),
        { value: NEW, label: r.newReserve },
    ];

    return (
        <FormDialog
            {...dialog}
            title={r.releaseOf(reserve.name)}
            line={r.releaseLine(money(reserve.balance))}
            submit={r.releaseSubmit}
            onSubmit={() => {
                form.transform(({ to, number, name, purpose, ...data }) =>
                    to === NEW ? { ...data, number, name, purpose: purpose || null } : { ...data, to: Number(to) },
                );
                form.post(`${BASE}/${reserve.account}/overboeking`, {
                    preserveScroll: true,
                    onSuccess: () => dialog.onOpenChange(false),
                });
            }}
        >
            <Field data-invalid={error('to') ? true : undefined}>
                <FieldLabel htmlFor={`${id}-target`}>{r.target}</FieldLabel>
                <Select
                    items={items}
                    value={form.data.to}
                    onValueChange={(value: string | null) => value && form.setData('to', value)}
                >
                    <SelectTrigger id={`${id}-target`} className="w-full">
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
                <FieldError>{error('to')}</FieldError>
            </Field>
            {form.data.to === NEW && (
                <>
                    <div className="grid grid-cols-[6rem_1fr] gap-3">
                        <Field data-invalid={error('number') ? true : undefined}>
                            <FieldLabel htmlFor={`${id}-number`}>{r.newNumber}</FieldLabel>
                            <Input
                                id={`${id}-number`}
                                value={form.data.number}
                                inputMode="numeric"
                                required
                                className="tabular-nums"
                                aria-invalid={error('number') ? true : undefined}
                                onChange={(event) => form.setData('number', event.currentTarget.value)}
                            />
                            <FieldError>{error('number')}</FieldError>
                        </Field>
                        <Field data-invalid={error('name') ? true : undefined}>
                            <FieldLabel htmlFor={`${id}-name`}>{r.newName}</FieldLabel>
                            <Input
                                id={`${id}-name`}
                                value={form.data.name}
                                required
                                aria-invalid={error('name') ? true : undefined}
                                onChange={(event) => form.setData('name', event.currentTarget.value)}
                            />
                            <FieldError>{error('name')}</FieldError>
                        </Field>
                    </div>
                    <Field>
                        <FieldLabel htmlFor={`${id}-purpose`}>{r.newPurpose}</FieldLabel>
                        <Textarea
                            id={`${id}-purpose`}
                            value={form.data.purpose}
                            maxLength={500}
                            onChange={(event) => form.setData('purpose', event.currentTarget.value)}
                        />
                    </Field>
                </>
            )}
            <AmountInput
                label={r.amount}
                defaultCents={reserve.balance}
                required
                error={error('cents') || undefined}
                onCents={(cents) => form.setData('cents', cents)}
            />
            <DecidedByField
                id={`${id}-by`}
                value={form.data.decided_by}
                onValue={(by) => form.setData('decided_by', by)}
            />
            <DatePicker
                name="decided_on"
                label={r.decidedOn}
                defaultValue={today}
                error={error('decided_on') || undefined}
                onValue={(value) => form.setData('decided_on', value)}
            />
            <Field data-invalid={error('reason') ? true : undefined}>
                <FieldLabel htmlFor={`${id}-reason`}>{r.reason}</FieldLabel>
                <Textarea
                    id={`${id}-reason`}
                    value={form.data.reason}
                    required
                    maxLength={500}
                    aria-invalid={error('reason') ? true : undefined}
                    onChange={(event) => form.setData('reason', event.currentTarget.value)}
                />
                <FieldError>{error('reason')}</FieldError>
            </Field>
        </FormDialog>
    );
}
