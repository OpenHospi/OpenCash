// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link } from '@inertiajs/react';
import { ChevronRightIcon, CircleAlertIcon, TriangleAlertIcon } from 'lucide-react';
import { Fragment } from 'react';

import { type Subkostenplaats, SubkostenplaatsenTable } from '@/components/subkostenplaatsen-table';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from '@/components/ui/collapsible';
import { Field, FieldLabel } from '@/components/ui/field';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip';
import { useFormat, useMessages } from '@/lang';

/** A version of the begroting: its key in the figures and the name the penningmeester gave it. */
export interface BudgetVersion {
    key: string;
    name: string;
}

/** The figures of one row: the budgets of the versions shown, the realisatie and the difference the server computed. */
interface Figures {
    budgets: Record<string, { baten: number; lasten: number }>;
    baten: number;
    lasten: number;
    saldo: number;
    /** The realised saldo less the begrote saldo of the last version shown; null without a version. */
    verschil: number | null;
    /** The warning on the lasten of a kostenplaats: past the threshold, or over budget above 100%. */
    warning: 'near' | 'over' | null;
}

interface Row extends Figures {
    /** The heading of its range of a hundred, as "300 Commissies", when the vereniging names ranges. */
    group: string | null;
    number: string;
    kostenplaats: string;
    active: boolean;
    href: string;
    subkostenplaatsen: Subkostenplaats[] | null;
}

/** The budget report as the server computed it for the versions shown. */
export interface BudgetData {
    total: Figures;
    rows: Row[];
    /** The one budget line of the vereniging that belongs to no kostenplaats; null without a version. */
    onvoorzien: Figures | null;
    /** The planned toevoeging and onttrekking per reserve against the booked resultaatbestemming. */
    reserveringen?: {
        kind: 'toevoeging' | 'onttrekking';
        reserve: string;
        budgets: Record<string, number>;
        booked: number;
    }[];
}

/**
 * Shows the budget per kostenplaats against the realisatie, under the named ranges of a hundred,
 * with Onvoorzien and the reserveringen below. Without a version it shows the realisatie and saldo.
 */
export function BudgetReport({ data, versions, year }: { data: BudgetData; versions: BudgetVersion[]; year: string }) {
    const t = useMessages();
    const b = t.begroting;
    const { money } = useFormat();
    const columns = 2 * versions.length + 4;

    return (
        <div className="flex flex-col gap-6">
            <div className="overflow-hidden rounded-lg border">
                <Table stickyColumn>
                    <TableCaption className="sr-only">{b.caption(year)}</TableCaption>
                    <TableHeader className="bg-muted">
                        <TableRow>
                            <TableHead rowSpan={2} scope="col">
                                {t.common.kostenplaats}
                            </TableHead>
                            {versions.map((version) => (
                                <TableHead key={version.key} colSpan={2} scope="colgroup" className="text-center">
                                    {version.name}
                                </TableHead>
                            ))}
                            <TableHead colSpan={2} scope="colgroup" className="text-center">
                                {b.realisatie}
                            </TableHead>
                            <TableHead rowSpan={2} scope="col" className="text-right">
                                {versions.length > 0 ? b.verschil : b.saldo}
                            </TableHead>
                        </TableRow>
                        <TableRow>
                            {[...versions.map((version) => version.key), 'realisatie'].map((group) => (
                                <Fragment key={group}>
                                    <TableHead scope="col" className="text-right">
                                        {b.baten}
                                    </TableHead>
                                    <TableHead scope="col" className="text-right">
                                        {b.lasten}
                                    </TableHead>
                                </Fragment>
                            ))}
                        </TableRow>
                    </TableHeader>
                    <TableBody>
                        <TableRow className="bg-muted/50 font-medium">
                            <TableHead scope="row">{t.common.total}</TableHead>
                            <Cells figures={data.total} versions={versions} />
                        </TableRow>
                    </TableBody>
                    {data.rows.map((row, index) => {
                        const heading =
                            row.group !== null && row.group !== data.rows[index - 1]?.group ? row.group : null;
                        const [number, ...name] = heading?.split(' ') ?? [];
                        return (
                            <Fragment key={row.number}>
                                {heading && (
                                    <TableBody>
                                        <TableRow className="hover:bg-transparent">
                                            <TableHead colSpan={columns} scope="colgroup" className="pt-6 font-medium">
                                                <span className="sticky left-2 inline-block">
                                                    <span className="text-muted-foreground tabular-nums">{number}</span>
                                                    {name.length > 0 && ` ${name.join(' ')}`}
                                                </span>
                                            </TableHead>
                                        </TableRow>
                                    </TableBody>
                                )}
                                <BudgetRow row={row} versions={versions} columns={columns} />
                            </Fragment>
                        );
                    })}
                    {data.onvoorzien && (
                        <TableBody>
                            <TableRow>
                                <TableHead scope="row" className="pl-11 font-normal">
                                    {b.onvoorzien}
                                </TableHead>
                                <Cells figures={data.onvoorzien} versions={versions} />
                            </TableRow>
                        </TableBody>
                    )}
                </Table>
            </div>
            {data.reserveringen && data.reserveringen.length > 0 && (
                <Card>
                    <CardHeader>
                        <CardTitle>
                            <h2>{b.reserveringen}</h2>
                        </CardTitle>
                    </CardHeader>
                    <CardContent>
                        <Table stickyColumn>
                            <TableCaption className="sr-only">{b.reserveringen}</TableCaption>
                            <TableHeader>
                                <TableRow>
                                    <TableHead scope="col">{t.common.description}</TableHead>
                                    {versions.map((version) => (
                                        <TableHead key={version.key} scope="col" className="text-right">
                                            {version.name}
                                        </TableHead>
                                    ))}
                                    <TableHead scope="col" className="text-right">
                                        {b.realisatie}
                                    </TableHead>
                                </TableRow>
                            </TableHeader>
                            <TableBody>
                                {data.reserveringen.map((row) => (
                                    <TableRow key={`${row.kind}-${row.reserve}`}>
                                        <TableHead scope="row" className="font-normal whitespace-normal">
                                            {b.kinds[row.kind](row.reserve)}
                                        </TableHead>
                                        {versions.map((version) => (
                                            <TableCell key={version.key} className="text-right tabular-nums">
                                                {money(row.budgets[version.key] ?? 0)}
                                            </TableCell>
                                        ))}
                                        <TableCell className="text-right tabular-nums">{money(row.booked)}</TableCell>
                                    </TableRow>
                                ))}
                            </TableBody>
                        </Table>
                    </CardContent>
                </Card>
            )}
        </div>
    );
}

/** The budget, realisatie and difference cells of one row; the difference carries its sign and, when short, an icon with text for a screen reader. */
function Cells({ figures, versions }: { figures: Figures; versions: BudgetVersion[] }) {
    const { money, signed } = useFormat();

    return (
        <>
            {versions.map((version) => (
                <Fragment key={version.key}>
                    <TableCell className="text-right tabular-nums">
                        {money(figures.budgets[version.key]?.baten ?? 0)}
                    </TableCell>
                    <TableCell className="text-right tabular-nums">
                        {money(figures.budgets[version.key]?.lasten ?? 0)}
                    </TableCell>
                </Fragment>
            ))}
            <TableCell className="text-right tabular-nums">{money(figures.baten)}</TableCell>
            <TableCell className="text-right tabular-nums">{money(figures.lasten)}</TableCell>
            <TableCell className="text-right tabular-nums">
                {figures.verschil === null ? (
                    money(figures.saldo)
                ) : (
                    <span className="inline-flex items-center justify-end gap-1">
                        {figures.warning && <BudgetWarningMark warning={figures.warning} />}
                        {signed(figures.verschil)}
                    </span>
                )}
            </TableCell>
        </>
    );
}

/** One kostenplaats of the report, which opens to baten, lasten and saldo per subkostenplaats. */
function BudgetRow({ row, versions, columns }: { row: Row; versions: BudgetVersion[]; columns: number }) {
    const t = useMessages();
    const name = row.kostenplaats;

    return (
        <Collapsible render={<TableBody />}>
            <TableRow>
                <TableHead scope="row" className="font-normal whitespace-normal">
                    <div className="flex items-center gap-1">
                        {row.subkostenplaatsen ? (
                            <CollapsibleTrigger
                                render={
                                    <Button
                                        variant="ghost"
                                        size="icon-sm"
                                        aria-label={t.subkostenplaatsen.show(name)}
                                        className="group/trigger"
                                    />
                                }
                            >
                                <ChevronRightIcon className="transition-transform group-data-panel-open/trigger:rotate-90" />
                            </CollapsibleTrigger>
                        ) : (
                            <span className="size-8 shrink-0" />
                        )}
                        <Link href={row.href} className="underline-offset-4 hover:underline">
                            <span className="text-muted-foreground tabular-nums">{row.number}</span> {name}
                        </Link>
                        {!row.active && (
                            <Badge variant="outline" className="ml-1">
                                {t.kostenplaatsen.inactive}
                            </Badge>
                        )}
                    </div>
                </TableHead>
                <Cells figures={row} versions={versions} />
            </TableRow>
            {row.subkostenplaatsen && (
                <CollapsibleContent render={<TableRow />}>
                    <TableCell colSpan={columns} className="bg-muted/50 py-3 pl-11">
                        <SubkostenplaatsenTable kostenplaats={name} subkostenplaatsen={row.subkostenplaatsen} />
                    </TableCell>
                </CollapsibleContent>
            )}
        </Collapsible>
    );
}

/**
 * Picks the budget version: each one by name, voorlopig until the ALV adopted it, and with two or
 * more, every version side by side.
 */
export function VersionSelect({
    versions,
    value,
    onChange,
}: {
    versions: (BudgetVersion & { adoptedOn?: string | null })[];
    value: string;
    onChange: (value: string) => void;
}) {
    const b = useMessages().begroting;
    const items = [
        ...versions.map((version) => ({
            value: version.key,
            label: version.adoptedOn === null ? b.voorlopigName(version.name) : version.name,
        })),
        ...(versions.length > 1 ? [{ value: 'vergelijken', label: b.compare }] : []),
    ];

    return (
        <Field orientation="horizontal" className="w-auto">
            <FieldLabel htmlFor="budget-version" className="flex-none">
                {b.version}
            </FieldLabel>
            <Select items={items} value={value} onValueChange={(next: string | null) => next && onChange(next)}>
                <SelectTrigger id="budget-version" className="w-64">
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
    );
}

/**
 * The icon of a budget warning, a triangle near the budget and a circle over it, with its text
 * in a tooltip, shown, or left out where the text beside it says it already.
 */
export function BudgetWarningMark({
    warning,
    text = 'tooltip',
}: {
    warning: 'near' | 'over';
    text?: 'tooltip' | 'visible' | 'none';
}) {
    const label = useMessages().begroting.warnings[warning];
    const Icon = warning === 'over' ? CircleAlertIcon : TriangleAlertIcon;

    if (text === 'tooltip') {
        return (
            <Tooltip>
                <TooltipTrigger render={<Button variant="ghost" size="icon-xs" aria-label={label} />}>
                    <Icon aria-hidden />
                </TooltipTrigger>
                <TooltipContent>{label}</TooltipContent>
            </Tooltip>
        );
    }
    return (
        <>
            <Icon className="size-4 shrink-0" aria-hidden />
            {text === 'visible' && <span>{label}</span>}
        </>
    );
}
