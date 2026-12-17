// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { InfoIcon } from 'lucide-react';
import { Fragment } from 'react';

import { AccountLink } from '@/components/account-link';
import { Button } from '@/components/ui/button';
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
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip';
import { useFormat, useMessages } from '@/lang';

/** An account line of the balans or the staat; `id` is null for a line no account holds yet. */
export interface ReportLine {
    id: number | null;
    number: string;
    name: string;
    cents: number;
    /** The amount of the prior year; null when the report has no prior year. */
    previous: number | null;
}

/** What the prior-year column holds: the boekjaar before, the beginbalans of a first boekjaar, or nothing. */
export type Prior = { label: string } | { beginbalans: true } | null;

/** The accounts of one RGS category under its heading. */
export interface ReportGroup {
    heading: string;
    lines: ReportLine[];
}

/** Names the prior-year column, with a note when OpenCash holds no figures for it. */
export function PriorHeading({ prior }: { prior: Prior }) {
    const t = useMessages();
    if (prior === null) {
        return (
            <span className="inline-flex items-center gap-1">
                {t.rapporten.previous}
                <Tooltip>
                    <TooltipTrigger
                        render={
                            <Button type="button" variant="ghost" size="icon-xs" aria-label={t.rapporten.noPrevious} />
                        }
                    >
                        <InfoIcon />
                    </TooltipTrigger>
                    <TooltipContent className="max-w-64">{t.rapporten.noPrevious}</TooltipContent>
                </Tooltip>
            </span>
        );
    }
    return <>{'label' in prior ? prior.label : t.rapporten.beginbalans}</>;
}

/** One side of the balans or the staat: the groups with their accounts beside the prior year, and the totals the server computed. */
export function ReportGroups({
    title,
    year,
    boekjaar,
    groups,
    total,
    prior,
    previousTotal,
}: {
    title: string;
    year: string;
    boekjaar: number;
    groups: ReportGroup[];
    total: number;
    prior: Prior;
    previousTotal: number | null;
}) {
    const t = useMessages();
    const { money } = useFormat();
    const previous = (cents: number | null) => (cents === null ? '' : money(cents));

    return (
        <div className="overflow-hidden rounded-lg border">
            <Table>
                <TableCaption className="sr-only">{t.rapporten.caption(title, year)}</TableCaption>
                <TableHeader className="bg-muted">
                    <TableRow>
                        <TableHead>{title}</TableHead>
                        <TableHead className="text-right">{year}</TableHead>
                        <TableHead className="text-right text-muted-foreground">
                            <PriorHeading prior={prior} />
                        </TableHead>
                    </TableRow>
                </TableHeader>
                <TableBody>
                    {groups.map((group) => (
                        <Fragment key={group.heading}>
                            <TableRow className="bg-muted/50 hover:bg-muted/50">
                                <TableHead scope="colgroup" colSpan={3} className="font-semibold">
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
                                    <TableCell className="text-right text-muted-foreground tabular-nums">
                                        {previous(line.previous)}
                                    </TableCell>
                                </TableRow>
                            ))}
                        </Fragment>
                    ))}
                </TableBody>
                <TableFooter>
                    <TableRow>
                        <TableHead scope="row">{t.common.total}</TableHead>
                        <TableCell className="text-right tabular-nums">{money(total)}</TableCell>
                        <TableCell className="text-right text-muted-foreground tabular-nums">
                            {previous(previousTotal)}
                        </TableCell>
                    </TableRow>
                </TableFooter>
            </Table>
        </div>
    );
}
