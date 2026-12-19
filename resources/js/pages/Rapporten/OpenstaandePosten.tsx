// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, router } from '@inertiajs/react';

import { DatePicker } from '@/components/DatePicker';
import { ExportMenu } from '@/components/export-menu';
import { Page } from '@/components/page';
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
import { useFormat, useMessages } from '@/lang';

/** A relatie with something open, or with `relatie` null the lines without one (Overig). */
interface Line {
    relatie: number | null;
    name: string | null;
    receivable: number;
    payable: number;
}

interface Props {
    /** The date the list holds, as an ISO date. */
    datum: string;
    lines: Line[];
    total: { receivable: number; payable: number };
}

/** Who owes the vereniging and whom it owes on a date, per relatie, with the totals the server computed (#963). */
export default function OpenstaandePosten({ datum, lines, total }: Props) {
    const t = useMessages();
    const r = t.relaties;
    const { money } = useFormat();
    const amount = (cents: number) => (cents === 0 ? '' : money(cents));
    const href = `/rapporten/openstaande-posten?datum=${datum}`;

    return (
        <Page
            title={t.navigation.openstaandePosten}
            crumbs={[{ label: t.navigation.rapporten }]}
            action={<ExportMenu href={href} />}
            filters={
                <div className="w-full sm:w-64">
                    <DatePicker
                        key={datum}
                        name="datum"
                        label={t.rapporten.onDate}
                        defaultValue={datum}
                        onValue={(value) => router.get('/rapporten/openstaande-posten', { datum: value })}
                    />
                </div>
            }
        >
            {lines.length === 0 ? (
                <p className="text-sm text-muted-foreground">{t.rapporten.nothingOpen}</p>
            ) : (
                <div className="overflow-x-auto rounded-lg border">
                    <Table>
                        <TableCaption className="sr-only">{`${t.navigation.openstaandePosten}, ${datum}`}</TableCaption>
                        <TableHeader className="bg-muted">
                            <TableRow>
                                <TableHead scope="col">{r.name}</TableHead>
                                <TableHead scope="col" className="text-right">
                                    {r.receivable}
                                </TableHead>
                                <TableHead scope="col" className="text-right">
                                    {r.payable}
                                </TableHead>
                            </TableRow>
                        </TableHeader>
                        <TableBody>
                            {lines.map((line) => (
                                <TableRow key={line.relatie ?? 'overig'}>
                                    <TableHead scope="row" className="font-normal whitespace-normal">
                                        {line.relatie === null ? (
                                            r.overig
                                        ) : (
                                            <Link href={`/relaties/${line.relatie}`} className="hover:underline">
                                                {line.name}
                                            </Link>
                                        )}
                                    </TableHead>
                                    <TableCell className="text-right tabular-nums">{amount(line.receivable)}</TableCell>
                                    <TableCell className="text-right tabular-nums">{amount(line.payable)}</TableCell>
                                </TableRow>
                            ))}
                        </TableBody>
                        <TableFooter>
                            <TableRow>
                                <TableHead scope="row">{t.common.total}</TableHead>
                                <TableCell className="text-right tabular-nums">{money(total.receivable)}</TableCell>
                                <TableCell className="text-right tabular-nums">{money(total.payable)}</TableCell>
                            </TableRow>
                        </TableFooter>
                    </Table>
                </div>
            )}
        </Page>
    );
}
