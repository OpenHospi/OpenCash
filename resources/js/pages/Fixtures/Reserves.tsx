// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { Link } from '@inertiajs/react';
import { ArrowRightLeftIcon, ChevronRightIcon, CircleAlertIcon, ClockIcon, InfoIcon, PlusIcon } from 'lucide-react';
import { useState } from 'react';

import { DatePicker } from '@/components/DatePicker';
import { ExportMenu } from '@/components/export-menu';
import { FormDialog } from '@/components/form-dialog';
import { Page } from '@/components/page';
import { type RowAction, type RowDialog, RowActions, rowActionsCell } from '@/components/row-actions';
import { Alert, AlertAction, AlertTitle } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from '@/components/ui/collapsible';
import { Button } from '@/components/ui/button';
import { Field, FieldLabel, FieldLegend, FieldSet } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { RadioGroup, RadioGroupItem } from '@/components/ui/radio-group';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { Textarea } from '@/components/ui/textarea';
import { useFormat, useMessages } from '@/lang';

/** One boekjaar of a reserve; `moved` is the herbestemming into it, negative out of it. */
interface Movement {
    year: string;
    open?: boolean;
    begin: number;
    added: number;
    withdrawn: number;
    moved: number;
    end: number;
}

interface Reserve {
    number: string;
    name: string;
    purpose: string;
    decided: string;
    general: boolean;
    balance: number;
    /** The last boekjaar with a movement, the open one included. */
    lastMoved: string | null;
    unusedSince: string | null;
    floor: { cents: number; below: boolean } | null;
    movements: Movement[];
}

/** Shows every reserve with the ALV decision behind it and its movement per boekjaar, herbestemmingen included. */
/** A transfer between two reserves on the date the ALV or the bestuur decided it. */
interface Redesignation {
    from: string;
    to: string;
    cents: number;
    date: string;
    by: 'alv' | 'bestuur';
}

export default function Reserves({
    canBook,
    reserves,
    redesignations,
    open,
}: {
    canBook: boolean;
    reserves: Reserve[];
    redesignations: Redesignation[];
    open: { year: string; href: string };
}) {
    const t = useMessages();
    const r = t.reserves;
    const { date, money } = useFormat();

    const actions = (reserve: Reserve): RowAction[] => [
        ...(reserve.general
            ? []
            : [
                  {
                      label: r.release,
                      icon: ArrowRightLeftIcon,
                      disabled: reserve.balance === 0,
                      dialog: (dialog: RowDialog) => (
                          <Redesignate
                              reserve={reserve}
                              targets={reserves.filter((other) => other.number !== reserve.number)}
                              dialog={dialog}
                          />
                      ),
                  },
              ]),
        { label: r.addition, icon: PlusIcon, href: open.href },
    ];

    return (
        <Page
            title={t.navigation.reserves}
            action={<ExportMenu />}
            crumbs={[{ label: t.navigation.rapporten, href: '/_fixtures/rapporten/balans' }]}
        >
            <Alert>
                <InfoIcon />
                <AlertTitle>{r.open(open.year)}</AlertTitle>
                <AlertAction>
                    <Button variant="outline" size="sm" nativeButton={false} render={<Link href={open.href} />}>
                        {t.navigation.jaarafsluiting}
                    </Button>
                </AlertAction>
            </Alert>
            {redesignations.length > 0 && (
                <section aria-labelledby="redesignations" className="flex flex-col gap-3">
                    <h2 id="redesignations" className="font-medium">
                        {r.redesignations(open.year)}
                    </h2>
                    <div className="overflow-x-auto rounded-lg border">
                        <Table aria-labelledby="redesignations">
                            <TableHeader className="bg-muted">
                                <TableRow>
                                    <TableHead scope="col">{t.common.date}</TableHead>
                                    <TableHead scope="col">{r.from}</TableHead>
                                    <TableHead scope="col">{r.target}</TableHead>
                                    <TableHead scope="col" className="hidden sm:table-cell">
                                        {r.decidedBy}
                                    </TableHead>
                                    <TableHead scope="col" className="text-right">
                                        {t.common.amount}
                                    </TableHead>
                                </TableRow>
                            </TableHeader>
                            <TableBody>
                                {redesignations.map((move) => (
                                    <TableRow key={`${move.from}-${move.to}-${move.date}`}>
                                        <TableCell className="tabular-nums">{date(move.date)}</TableCell>
                                        <TableHead scope="row" className="font-normal whitespace-normal">
                                            {move.from}
                                        </TableHead>
                                        <TableCell className="whitespace-normal">{move.to}</TableCell>
                                        <TableCell className="hidden sm:table-cell">{r.by[move.by]}</TableCell>
                                        <TableCell className="text-right tabular-nums">{money(move.cents)}</TableCell>
                                    </TableRow>
                                ))}
                            </TableBody>
                        </Table>
                    </div>
                </section>
            )}
            <div className="overflow-x-auto rounded-lg border">
                <Table>
                    <TableCaption className="sr-only">{t.navigation.reserves}</TableCaption>
                    <TableHeader className="bg-muted">
                        <TableRow>
                            <TableHead scope="col">{r.reserve}</TableHead>
                            <TableHead scope="col" className="hidden lg:table-cell">
                                {r.purpose}
                            </TableHead>
                            <TableHead scope="col" className="hidden sm:table-cell">
                                {r.lastMoved}
                            </TableHead>
                            <TableHead scope="col" className="text-right">
                                {r.balance}
                            </TableHead>
                            {canBook && (
                                <TableHead scope="col" className="w-12">
                                    <span className="sr-only">{t.common.actions}</span>
                                </TableHead>
                            )}
                        </TableRow>
                    </TableHeader>
                    {reserves.map((reserve) => (
                        <ReserveRow
                            key={reserve.number}
                            reserve={reserve}
                            columns={canBook ? 5 : 4}
                            actions={canBook ? actions(reserve) : null}
                        />
                    ))}
                </Table>
            </div>
        </Page>
    );
}

/** One reserve with its balance and ALV decision, which opens to its movement per boekjaar. */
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
                        <div className="flex flex-col">
                            <span className="flex flex-wrap items-center gap-2">
                                <span>
                                    <span className="text-muted-foreground tabular-nums">{reserve.number}</span>{' '}
                                    {reserve.name}
                                </span>
                                {reserve.unusedSince && (
                                    <Badge variant="outline">
                                        <ClockIcon data-icon="inline-start" />
                                        {r.unused(reserve.unusedSince)}
                                    </Badge>
                                )}
                                {reserve.floor && (
                                    <Badge variant="outline">
                                        {reserve.floor.below && <CircleAlertIcon data-icon="inline-start" />}
                                        {reserve.floor.below
                                            ? r.below(money(reserve.floor.cents))
                                            : r.floor(money(reserve.floor.cents))}
                                    </Badge>
                                )}
                            </span>
                            <span className="text-xs text-muted-foreground">{r.decided(date(reserve.decided))}</span>
                        </div>
                    </div>
                </TableHead>
                <TableCell className="hidden whitespace-normal lg:table-cell">{reserve.purpose}</TableCell>
                <TableCell className="hidden tabular-nums sm:table-cell">{reserve.lastMoved ?? ''}</TableCell>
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

/**
 * Releases a bestemmingsreserve or gives it another purpose: a transfer to the algemene reserve, to
 * another bestemmingsreserve or to a new one, booked on the decision date outside the result.
 */
function Redesignate({ reserve, targets, dialog }: { reserve: Reserve; targets: Reserve[]; dialog: RowDialog }) {
    const t = useMessages();
    const r = t.reserves;
    const { money } = useFormat();
    const [target, setTarget] = useState(targets[0]?.number ?? 'nieuw');
    const items = [
        ...targets.map((candidate) => ({ value: candidate.number, label: `${candidate.number} ${candidate.name}` })),
        { value: 'nieuw', label: r.newReserve },
    ];

    return (
        <FormDialog
            {...dialog}
            title={r.releaseOf(reserve.name)}
            line={r.releaseLine(money(reserve.balance))}
            submit={r.releaseSubmit}
        >
            <Field>
                <FieldLabel htmlFor="redesignate-target">{r.target}</FieldLabel>
                <Select
                    items={items}
                    value={target}
                    onValueChange={(value: string | null) => value && setTarget(value)}
                >
                    <SelectTrigger id="redesignate-target" className="w-full">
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
            </Field>
            {target === 'nieuw' && (
                <div className="grid grid-cols-[6rem_1fr] gap-3">
                    <Field>
                        <FieldLabel htmlFor="redesignate-number">{r.newNumber}</FieldLabel>
                        <Input
                            id="redesignate-number"
                            name="number"
                            inputMode="numeric"
                            pattern="[0-9]{4}"
                            maxLength={4}
                            required
                            className="tabular-nums"
                        />
                    </Field>
                    <Field>
                        <FieldLabel htmlFor="redesignate-name">{r.newName}</FieldLabel>
                        <Input id="redesignate-name" name="name" required />
                    </Field>
                </div>
            )}
            <FieldSet>
                <FieldLegend variant="label">{r.decidedBy}</FieldLegend>
                <RadioGroup name="by" defaultValue="alv" className="flex gap-4">
                    {(['alv', 'bestuur'] as const).map((by) => (
                        <Field key={by} orientation="horizontal" className="w-auto">
                            <RadioGroupItem value={by} id={`redesignate-by-${by}`} />
                            <FieldLabel htmlFor={`redesignate-by-${by}`} className="font-normal">
                                {r.by[by]}
                            </FieldLabel>
                        </Field>
                    ))}
                </RadioGroup>
            </FieldSet>
            <DatePicker name="decided" label={r.decidedOn} />
            <Field>
                <FieldLabel htmlFor="redesignate-reason">{r.reason}</FieldLabel>
                <Textarea id="redesignate-reason" name="reason" required />
            </Field>
        </FormDialog>
    );
}
