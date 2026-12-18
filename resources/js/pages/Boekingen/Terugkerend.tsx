// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, router } from '@inertiajs/react';
import { PlusIcon, RepeatIcon, SquareIcon } from 'lucide-react';

import { Page } from '@/components/page';
import { RowActions, rowActionsCell } from '@/components/row-actions';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Empty, EmptyHeader, EmptyMedia, EmptyTitle } from '@/components/ui/empty';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useFormat, useMessages } from '@/lang';
import type { Messages } from '@/lang/nl';

/** A recurring booking as the server describes it. */
export interface Recurring {
    id: number;
    kind: keyof Messages['newBooking']['kinds'];
    description: string | null;
    /** The amount of each booking, or null when the form has none. */
    cents: number | null;
    interval: keyof Messages['recurring']['intervals'];
    /** The date of the next booking. */
    next: string;
    ends: string | null;
    /** Whether a booking is still to come. */
    running: boolean;
    iban: string | null;
}

/** Lists the recurring bookings; Te verwerken proposes each on its due date (#604). */
export default function Terugkerend({ recurring }: { recurring: Recurring[] }) {
    const t = useMessages();
    const r = t.recurring;
    const { date, money } = useFormat();

    return (
        <Page
            title={t.navigation.terugkerend}
            crumbs={[{ label: t.navigation.boekingen, href: '/boekingen' }]}
            action={
                <Button nativeButton={false} render={<Link href="/boekingen/nieuw" />}>
                    <PlusIcon data-icon="inline-start" />
                    {t.boekingen.new}
                </Button>
            }
        >
            {recurring.length === 0 ? (
                <Empty className="border border-dashed">
                    <EmptyHeader>
                        <EmptyMedia variant="icon">
                            <RepeatIcon />
                        </EmptyMedia>
                        <EmptyTitle>{r.none}</EmptyTitle>
                    </EmptyHeader>
                </Empty>
            ) : (
                <div className="overflow-x-auto rounded-lg border">
                    <Table>
                        <TableCaption className="sr-only">{t.navigation.terugkerend}</TableCaption>
                        <TableHeader className="bg-muted">
                            <TableRow>
                                <TableHead scope="col">{t.common.description}</TableHead>
                                <TableHead scope="col" className="hidden sm:table-cell">
                                    {r.interval}
                                </TableHead>
                                <TableHead scope="col">{r.next}</TableHead>
                                <TableHead scope="col" className="text-right">
                                    {t.common.amount}
                                </TableHead>
                                <TableHead scope="col">
                                    <span className="sr-only">{t.common.actions}</span>
                                </TableHead>
                            </TableRow>
                        </TableHeader>
                        <TableBody>
                            {recurring.map((item) => {
                                const name = item.description ?? t.newBooking.kinds[item.kind];
                                return (
                                    <TableRow key={item.id}>
                                        <TableCell className="whitespace-normal">
                                            <div className="flex flex-wrap items-center gap-2">
                                                <span className="font-medium">{name}</span>
                                                {!item.running && <Badge variant="outline">{r.ended}</Badge>}
                                            </div>
                                            <div className="text-muted-foreground">
                                                {[
                                                    t.newBooking.kinds[item.kind],
                                                    item.ends && r.until(date(item.ends)),
                                                    item.iban,
                                                ]
                                                    .filter(Boolean)
                                                    .join(' · ')}
                                            </div>
                                        </TableCell>
                                        <TableCell className="hidden sm:table-cell">
                                            {r.intervals[item.interval]}
                                        </TableCell>
                                        <TableCell className="tabular-nums">
                                            {item.running ? date(item.next) : ''}
                                        </TableCell>
                                        <TableCell className="text-right tabular-nums">
                                            {item.cents === null ? '' : money(item.cents)}
                                        </TableCell>
                                        <TableCell className={rowActionsCell}>
                                            <RowActions
                                                name={name}
                                                actions={[
                                                    {
                                                        label: r.stop,
                                                        icon: SquareIcon,
                                                        destructive: true,
                                                        onSelect: () =>
                                                            router.delete(`/boekingen/terugkerend/${item.id}`, {
                                                                preserveScroll: true,
                                                            }),
                                                    },
                                                ]}
                                            />
                                        </TableCell>
                                    </TableRow>
                                );
                            })}
                        </TableBody>
                    </Table>
                </div>
            )}
        </Page>
    );
}
