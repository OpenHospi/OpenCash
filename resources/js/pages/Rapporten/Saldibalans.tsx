// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link } from '@inertiajs/react';
import { XIcon } from 'lucide-react';

import { AccountLink, type AccountKind, KindBadge } from '@/components/account-link';
import { ExportMenu } from '@/components/export-menu';
import { BoekjaarSelect, type Boekjaren } from '@/components/boekjaar-select';
import { Page } from '@/components/page';
import { buttonVariants } from '@/components/ui/button';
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

interface Props {
    boekjaren: Boekjaren;
    rows: {
        id: number;
        number: string;
        name: string;
        kind: AccountKind;
        debit: number;
        credit: number;
        /** On the account of the result: the earlier result no resultaatbestemming booked yet, a profit positive. */
        unappropriated: number | null;
        /** The saldo of the boekjaar before, debit positive; null when the account had none. */
        previous: number | null;
    }[];
    total: { debit: number; credit: number };
    /** The boekjaar before, whose saldi show beside; null for a first boekjaar. */
    prior: { label: string } | null;
    /** The accounts the rows and totals are narrowed to; null for every account. */
    filter: 'debiteuren' | null;
}

/** The saldo of every account at the end of the boekjaar, with the totals the server computed. */
export default function Saldibalans({ boekjaren, rows, total, prior, filter }: Props) {
    const t = useMessages();
    const { money } = useFormat();
    const year = boekjaren.list.find((boekjaar) => boekjaar.id === boekjaren.shown)?.label ?? '';
    const amount = (cents: number) => (cents ? money(cents) : '');

    return (
        <Page
            title={t.navigation.saldibalans}
            crumbs={[{ label: t.navigation.rapporten }]}
            action={<ExportMenu href={`/rapporten/saldibalans?boekjaar=${boekjaren.shown}`} />}
            filters={<BoekjaarSelect boekjaren={boekjaren} href="/rapporten/saldibalans" />}
        >
            {filter && (
                <Link
                    href={`/rapporten/saldibalans?boekjaar=${boekjaren.shown}`}
                    aria-label={t.rapporten.clearFilter(t.rapporten.filters[filter])}
                    className={buttonVariants({ variant: 'secondary', size: 'sm', className: 'self-start' })}
                >
                    {t.rapporten.filters[filter]}
                    <XIcon data-icon="inline-end" />
                </Link>
            )}
            <div className="overflow-hidden rounded-lg border">
                <Table>
                    <TableCaption className="sr-only">
                        {t.rapporten.caption(t.navigation.saldibalans, year)}
                    </TableCaption>
                    <TableHeader className="bg-muted">
                        <TableRow>
                            <TableHead>{t.rapporten.account}</TableHead>
                            <TableHead className="hidden sm:table-cell">{t.rapporten.kind}</TableHead>
                            <TableHead className="text-right">{t.rapporten.debit}</TableHead>
                            <TableHead className="text-right">{t.rapporten.credit}</TableHead>
                            {prior && (
                                <TableHead className="hidden text-right text-muted-foreground md:table-cell">
                                    {prior.label}
                                </TableHead>
                            )}
                        </TableRow>
                    </TableHeader>
                    <TableBody>
                        {rows.map((row) => (
                            <TableRow key={row.id}>
                                <TableHead
                                    scope="row"
                                    className="font-normal whitespace-normal hyphens-auto max-sm:wrap-anywhere"
                                >
                                    <AccountLink
                                        number={row.number}
                                        name={row.name}
                                        href={`/rapporten/grootboek/${row.id}?boekjaar=${boekjaren.shown}`}
                                    />
                                    {row.unappropriated !== null && (
                                        <div className="text-xs text-muted-foreground">
                                            {t.rapporten.unappropriated(money(row.unappropriated))}
                                        </div>
                                    )}
                                </TableHead>
                                <TableCell className="hidden sm:table-cell">
                                    <KindBadge kind={row.kind} />
                                </TableCell>
                                <TableCell className="text-right tabular-nums">{amount(row.debit)}</TableCell>
                                <TableCell className="text-right tabular-nums">{amount(row.credit)}</TableCell>
                                {prior && (
                                    <TableCell className="hidden text-right text-muted-foreground tabular-nums md:table-cell">
                                        {row.previous === null ? '' : money(row.previous)}
                                    </TableCell>
                                )}
                            </TableRow>
                        ))}
                    </TableBody>
                    <TableFooter>
                        <TableRow>
                            <TableHead scope="row">{t.common.total}</TableHead>
                            <TableCell className="hidden sm:table-cell" />
                            <TableCell className="text-right tabular-nums">{money(total.debit)}</TableCell>
                            <TableCell className="text-right tabular-nums">{money(total.credit)}</TableCell>
                            {prior && <TableCell className="hidden md:table-cell" />}
                        </TableRow>
                    </TableFooter>
                </Table>
            </div>
        </Page>
    );
}
