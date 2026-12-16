// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { CircleAlertIcon, CircleCheckIcon, UploadIcon } from 'lucide-react';

import { type AccountKind, AccountLink, KindBadge } from '@/components/account-link';
import { AmountInput } from '@/components/AmountInput';
import { Page } from '@/components/page';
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
import { useFormat, useMessages } from '@/lang';

interface Row {
    number: string;
    name: string;
    kind: AccountKind;
    cents: number;
    previous: number | null;
    matches: boolean;
}

/** Takes one start balance per balance account, checked by the server against last year's eindsaldo. */
export default function Beginbalans({
    boekjaar,
    rows,
    total,
}: {
    boekjaar: string;
    rows: Row[];
    total: { debit: number; credit: number };
}) {
    const t = useMessages();
    const b = t.beginbalans;
    const { money } = useFormat();

    return (
        <Page
            title={`${t.navigation.beginbalans} ${boekjaar}`}
            crumbs={[{ label: t.navigation.jaarafsluiting, href: '/_fixtures/jaarafsluiting' }]}
            line={b.line}
            action={
                <Button variant="outline">
                    <UploadIcon data-icon="inline-start" />
                    {b.import}
                </Button>
            }
        >
            <form onSubmit={(event) => event.preventDefault()} className="flex flex-col gap-4">
                <div className="overflow-x-auto rounded-lg border">
                    <Table>
                        <TableCaption className="sr-only">{b.caption(boekjaar)}</TableCaption>
                        <TableHeader className="bg-muted">
                            <TableRow>
                                <TableHead scope="col">{t.rapporten.account}</TableHead>
                                <TableHead scope="col" className="hidden md:table-cell">
                                    {t.rapporten.kind}
                                </TableHead>
                                <TableHead scope="col" className="w-40 text-right">
                                    {b.start}
                                </TableHead>
                                <TableHead scope="col" className="hidden text-right sm:table-cell">
                                    {b.lastYear}
                                </TableHead>
                                <TableHead scope="col">{t.common.status}</TableHead>
                            </TableRow>
                        </TableHeader>
                        <TableBody>
                            {rows.map((row) => (
                                <TableRow key={row.number} className="hover:bg-transparent">
                                    <TableHead scope="row" className="font-normal whitespace-normal">
                                        <AccountLink number={row.number} name={row.name} />
                                    </TableHead>
                                    <TableCell className="hidden md:table-cell">
                                        <KindBadge kind={row.kind} />
                                    </TableCell>
                                    <TableCell>
                                        <AmountInput
                                            name={`saldo[${row.number}]`}
                                            label={`${b.start} ${row.number} ${row.name}`}
                                            hideLabel
                                            defaultCents={row.cents}
                                        />
                                    </TableCell>
                                    <TableCell className="hidden text-right tabular-nums sm:table-cell">
                                        {row.previous === null ? '' : money(row.previous)}
                                    </TableCell>
                                    <TableCell>
                                        <span className="flex items-center gap-1 text-sm">
                                            {row.matches ? (
                                                <CircleCheckIcon className="size-4 text-primary" />
                                            ) : (
                                                <CircleAlertIcon className="size-4" />
                                            )}
                                            {row.matches ? b.matches : b.differs}
                                        </span>
                                    </TableCell>
                                </TableRow>
                            ))}
                        </TableBody>
                        <TableFooter>
                            <TableRow>
                                <TableHead scope="row">{t.common.total}</TableHead>
                                <TableCell className="hidden md:table-cell" />
                                <TableCell className="text-right tabular-nums">
                                    {t.rapporten.debit} {money(total.debit)} · {t.rapporten.credit}{' '}
                                    {money(total.credit)}
                                </TableCell>
                                <TableCell className="hidden sm:table-cell" />
                                <TableCell />
                            </TableRow>
                        </TableFooter>
                    </Table>
                </div>
                <Button type="submit" className="self-start">
                    {t.common.save}
                </Button>
            </form>
        </Page>
    );
}
