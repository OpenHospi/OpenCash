// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router } from '@inertiajs/react';
import { useRef } from 'react';

import { BoekjaarSelect, type Boekjaren } from '@/components/boekjaar-select';
import { Page } from '@/components/page';
import { Button } from '@/components/ui/button';
import { Field, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useFormat, useMessages } from '@/lang';

interface Row {
    id: number;
    name: string;
    kind: 'onroerende_zaak' | 'roerende_zaak' | 'investeringsdienst';
    year: number;
    term: number;
    /** The proceeds of a levering in this boekjaar, which herziet the rest of the term at once. */
    levering: number | null;
    btw: number;
    share: number | null;
    deducted: number | null;
    allowed: number | null;
    herziening: number | null;
}

interface Props {
    boekjaren: Boekjaren;
    percentage: number | null;
    source: string | null;
    rows: Row[];
}

const REPORT = '/rapporten/herziening';

/** Shows the herziening of the btw on each fixed asset in its term, as the server computed it. */
export default function Herziening({ boekjaren, percentage, source, rows }: Props) {
    const t = useMessages();
    const h = t.herziening;
    const { money } = useFormat();
    const input = useRef<HTMLInputElement>(null);
    const amount = (cents: number | null) => (cents === null ? '' : money(cents));

    return (
        <Page
            title={t.navigation.herziening}
            crumbs={[{ label: t.navigation.rapporten }]}
            line={t.rapporten.reportOnly}
            filters={
                <>
                    <BoekjaarSelect boekjaren={boekjaren} href={REPORT} />
                    <form
                        className="flex items-end gap-2"
                        onSubmit={(event) => {
                            event.preventDefault();
                            router.get(REPORT, {
                                boekjaar: boekjaren.shown,
                                percentage: input.current?.value ?? '',
                            });
                        }}
                    >
                        <Field orientation="horizontal" className="w-auto">
                            <FieldLabel htmlFor="percentage" className="flex-none">
                                {h.percentage}
                            </FieldLabel>
                            <Input
                                ref={input}
                                id="percentage"
                                type="number"
                                min={0}
                                max={100}
                                inputMode="numeric"
                                className="w-20"
                                defaultValue={percentage ?? undefined}
                            />
                        </Field>
                        <Button type="submit" variant="outline">
                            {h.apply}
                        </Button>
                    </form>
                </>
            }
        >
            {rows.length === 0 ? (
                <p className="text-sm text-muted-foreground">{h.empty}</p>
            ) : (
                <>
                    {percentage === null && <p className="text-sm">{h.needsPercentage}</p>}
                    <div className="overflow-x-auto rounded-lg border">
                        <Table>
                            <TableCaption className="sr-only">{h.caption}</TableCaption>
                            <TableHeader className="bg-muted">
                                <TableRow>
                                    <TableHead scope="col">{t.vasteActiva.asset}</TableHead>
                                    <TableHead scope="col" className="text-right">
                                        {t.vasteActiva.btw}
                                    </TableHead>
                                    <TableHead scope="col" className="hidden text-right sm:table-cell">
                                        {h.share}
                                    </TableHead>
                                    <TableHead scope="col" className="hidden text-right md:table-cell">
                                        {h.deducted}
                                    </TableHead>
                                    <TableHead scope="col" className="hidden text-right md:table-cell">
                                        {h.allowed}
                                    </TableHead>
                                    <TableHead scope="col" className="text-right">
                                        {h.herziening}
                                    </TableHead>
                                </TableRow>
                            </TableHeader>
                            <TableBody>
                                {rows.map((row) => (
                                    <TableRow key={row.id}>
                                        <TableHead scope="row" className="font-normal whitespace-normal">
                                            {row.name}
                                            <div className="text-xs text-muted-foreground">
                                                {t.vasteActiva.kinds[row.kind]} · {h.year(row.year, row.term)}
                                                {row.levering !== null && ` · ${h.levering}`}
                                            </div>
                                        </TableHead>
                                        <TableCell className="text-right tabular-nums">{money(row.btw)}</TableCell>
                                        <TableCell className="hidden text-right tabular-nums sm:table-cell">
                                            {amount(row.share)}
                                        </TableCell>
                                        <TableCell className="hidden text-right tabular-nums md:table-cell">
                                            {amount(row.deducted)}
                                        </TableCell>
                                        <TableCell className="hidden text-right tabular-nums md:table-cell">
                                            {amount(row.allowed)}
                                        </TableCell>
                                        <TableCell className="text-right tabular-nums">
                                            {row.herziening === null ? '' : money(row.herziening)}
                                        </TableCell>
                                    </TableRow>
                                ))}
                            </TableBody>
                        </Table>
                    </div>
                </>
            )}
            {source && (
                <p className="text-xs text-muted-foreground">
                    {h.source}: {source}
                </p>
            )}
        </Page>
    );
}
