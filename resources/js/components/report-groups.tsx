// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Fragment } from 'react';

import { AccountLink } from '@/components/account-link';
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

/** An account line of the balans or the staat; `id` is null for a line no account holds yet. */
export interface ReportLine {
    id: number | null;
    number: string;
    name: string;
    cents: number;
}

/** The accounts of one RGS category under its heading. */
export interface ReportGroup {
    heading: string;
    lines: ReportLine[];
}

/** One side of the balans or the staat: the groups with their accounts and the total the server computed. */
export function ReportGroups({
    title,
    year,
    boekjaar,
    groups,
    total,
}: {
    title: string;
    year: string;
    boekjaar: number;
    groups: ReportGroup[];
    total: number;
}) {
    const t = useMessages();
    const { money } = useFormat();

    return (
        <div className="overflow-hidden rounded-lg border">
            <Table>
                <TableCaption className="sr-only">{t.rapporten.caption(title, year)}</TableCaption>
                <TableHeader className="bg-muted">
                    <TableRow>
                        <TableHead>{title}</TableHead>
                        <TableHead className="text-right">{year}</TableHead>
                    </TableRow>
                </TableHeader>
                <TableBody>
                    {groups.map((group) => (
                        <Fragment key={group.heading}>
                            <TableRow className="bg-muted/50 hover:bg-muted/50">
                                <TableHead scope="colgroup" colSpan={2} className="font-semibold">
                                    {group.heading}
                                </TableHead>
                            </TableRow>
                            {group.lines.map((line) => (
                                <TableRow key={line.id ?? line.name}>
                                    <TableHead
                                        scope="row"
                                        className="font-normal whitespace-normal hyphens-auto max-sm:wrap-anywhere"
                                    >
                                        {line.id === null ? (
                                            line.name
                                        ) : (
                                            <AccountLink
                                                number={line.number}
                                                name={line.name}
                                                href={`/rapporten/grootboek/${line.id}?boekjaar=${boekjaar}`}
                                            />
                                        )}
                                    </TableHead>
                                    <TableCell className="text-right tabular-nums">{money(line.cents)}</TableCell>
                                </TableRow>
                            ))}
                        </Fragment>
                    ))}
                </TableBody>
                <TableFooter>
                    <TableRow>
                        <TableHead scope="row">{t.common.total}</TableHead>
                        <TableCell className="text-right tabular-nums">{money(total)}</TableCell>
                    </TableRow>
                </TableFooter>
            </Table>
        </div>
    );
}
