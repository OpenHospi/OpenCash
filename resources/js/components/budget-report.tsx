// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { Link, router } from '@inertiajs/react';
import { ChevronRightIcon, CircleAlertIcon } from 'lucide-react';
import { Fragment } from 'react';

import { type Subkostenplaats, SubkostenplaatsenTable } from '@/components/subkostenplaatsen-table';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from '@/components/ui/collapsible';
import { Field, FieldLabel } from '@/components/ui/field';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useFormat, useMessages } from '@/lang';
import type { Messages } from '@/lang/nl';

type Version = 'begroting' | 'herbegroting';
type Choice = keyof Messages['begroting']['versions'];

/** The figures of one row: the budgets of the versions shown, the realisatie and the difference the server computed. */
interface Figures {
    budgets: Partial<Record<Version, { baten: number; lasten: number }>>;
    baten: number;
    lasten: number;
    verschil: number;
    over: boolean;
}

interface Row extends Figures {
    number: string;
    kostenplaats: string;
    active: boolean;
    href: string;
    subkostenplaatsen: Subkostenplaats[] | null;
}

/** The budget report as the server computed it for the chosen version. */
export interface BudgetData {
    version: string;
    versions: Version[];
    total: Figures;
    groups: { number: string; name: string; rows: Row[] }[];
    /** The one budget line of the vereniging that belongs to no kostenplaats. */
    onvoorzien: Figures;
    reserveringen: {
        kind: 'toevoeging' | 'onttrekking';
        reserve: string;
        budgets: Record<Version, number>;
        booked: number;
    }[];
}

/** Shows the budget per kostenplaats against the realisatie, grouped per hundred, with the reserveringen below. */
export function BudgetReport({ data, year }: { data: BudgetData; year: string }) {
    const t = useMessages();
    const b = t.begroting;
    const { money } = useFormat();
    const columns = 2 * data.versions.length + 4;

    return (
        <div className="flex flex-col gap-6">
            <Card>
                <CardContent>
                    <Table stickyColumn>
                        <TableCaption className="sr-only">{b.caption(year)}</TableCaption>
                        <TableHeader>
                            <TableRow>
                                <TableHead rowSpan={2} scope="col">
                                    {t.common.kostenplaats}
                                </TableHead>
                                {data.versions.map((version) => (
                                    <TableHead key={version} colSpan={2} scope="colgroup" className="text-center">
                                        {b.versions[version]}
                                    </TableHead>
                                ))}
                                <TableHead colSpan={2} scope="colgroup" className="text-center">
                                    {b.realisatie}
                                </TableHead>
                                <TableHead rowSpan={2} scope="col" className="text-right">
                                    {b.verschil}
                                </TableHead>
                            </TableRow>
                            <TableRow>
                                {[...data.versions, 'realisatie'].map((group) => (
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
                                <Cells figures={data.total} versions={data.versions} />
                            </TableRow>
                        </TableBody>
                        {data.groups.map((group) => (
                            <Fragment key={group.number}>
                                <TableBody>
                                    <TableRow className="hover:bg-transparent">
                                        <TableHead colSpan={columns} scope="colgroup" className="pt-6 font-medium">
                                            <span className="sticky left-2 inline-block">
                                                <span className="text-muted-foreground tabular-nums">
                                                    {group.number}
                                                </span>{' '}
                                                {group.name}
                                            </span>
                                        </TableHead>
                                    </TableRow>
                                </TableBody>
                                {group.rows.map((row) => (
                                    <BudgetRow key={row.number} row={row} versions={data.versions} columns={columns} />
                                ))}
                            </Fragment>
                        ))}
                        <TableBody>
                            <TableRow>
                                <TableHead scope="row" className="pl-11 font-normal">
                                    {b.onvoorzien}
                                </TableHead>
                                <Cells figures={data.onvoorzien} versions={data.versions} />
                            </TableRow>
                        </TableBody>
                    </Table>
                </CardContent>
            </Card>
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
                                {data.versions.map((version) => (
                                    <TableHead key={version} scope="col" className="text-right">
                                        {b.versions[version]}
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
                                    {data.versions.map((version) => (
                                        <TableCell key={version} className="text-right tabular-nums">
                                            {money(row.budgets[version])}
                                        </TableCell>
                                    ))}
                                    <TableCell className="text-right tabular-nums">{money(row.booked)}</TableCell>
                                </TableRow>
                            ))}
                        </TableBody>
                    </Table>
                </CardContent>
            </Card>
        </div>
    );
}

/** The budget, realisatie and difference cells of one row; the difference carries its sign and, when short, an icon with text for a screen reader. */
function Cells({ figures, versions }: { figures: Figures; versions: Version[] }) {
    const b = useMessages().begroting;
    const { money, signed } = useFormat();

    return (
        <>
            {versions.map((version) => (
                <Fragment key={version}>
                    <TableCell className="text-right tabular-nums">
                        {money(figures.budgets[version]?.baten ?? 0)}
                    </TableCell>
                    <TableCell className="text-right tabular-nums">
                        {money(figures.budgets[version]?.lasten ?? 0)}
                    </TableCell>
                </Fragment>
            ))}
            <TableCell className="text-right tabular-nums">{money(figures.baten)}</TableCell>
            <TableCell className="text-right tabular-nums">{money(figures.lasten)}</TableCell>
            <TableCell className="text-right tabular-nums">
                <span className="inline-flex items-center justify-end gap-1">
                    {figures.over && (
                        <>
                            <CircleAlertIcon className="size-4" aria-hidden />
                            <span className="sr-only">{b.over}</span>
                        </>
                    )}
                    {signed(figures.verschil)}
                </span>
            </TableCell>
        </>
    );
}

/** One kostenplaats of the report, which opens to baten, lasten and saldo per subkostenplaats. */
function BudgetRow({ row, versions, columns }: { row: Row; versions: Version[]; columns: number }) {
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

/** Picks the budget version; comparing shows the Begroting beside the Herbegroting of the H-ALV. */
export function VersionSelect({ version }: { version: string }) {
    const b = useMessages().begroting;
    const items = (Object.keys(b.versions) as Choice[]).map((value) => ({ value, label: b.versions[value] }));

    return (
        <Field orientation="horizontal" className="w-auto">
            <FieldLabel htmlFor="budget-version" className="flex-none">
                {b.version}
            </FieldLabel>
            <Select
                items={items}
                value={version}
                onValueChange={(value: string | null) =>
                    value && router.reload({ data: { versie: value }, only: ['data'] })
                }
            >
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
