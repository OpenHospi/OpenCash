// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, router } from '@inertiajs/react';
import { FilePenLineIcon, FolderOpenIcon, Trash2Icon } from 'lucide-react';

import { Page } from '@/components/page';
import { RowActions, rowActionsCell } from '@/components/row-actions';
import { Badge } from '@/components/ui/badge';
import { Empty, EmptyHeader, EmptyMedia, EmptyTitle } from '@/components/ui/empty';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useFormat, useMessages } from '@/lang';
import type { Messages } from '@/lang/nl';

interface Concept {
    id: number;
    kind: keyof Messages['newBooking']['kinds'];
    /** The day it was last saved. */
    saved: string;
    /** What the form holds so far; any of it may still be empty. */
    date: string | null;
    description: string | null;
    /** The total of its lines, or null for a memoriaal. */
    cents: number | null;
}

/** Lists the signed-in person's own concepts; each opens its form again (docs/ARCHITECTURE.md 4.12). */
export default function Concepten({ concepts }: { concepts: Concept[] }) {
    const t = useMessages();
    const { date, money } = useFormat();
    const open = (concept: Concept) => `/boekingen/nieuw?concept=${concept.id}`;

    return (
        <Page
            title={t.navigation.concepten}
            crumbs={[{ label: t.navigation.boekingen, href: '/boekingen' }]}
            line={t.boekingen.conceptsLine}
        >
            {concepts.length === 0 ? (
                <Empty className="border border-dashed">
                    <EmptyHeader>
                        <EmptyMedia variant="icon">
                            <FilePenLineIcon />
                        </EmptyMedia>
                        <EmptyTitle>{t.boekingen.noConcepts}</EmptyTitle>
                    </EmptyHeader>
                </Empty>
            ) : (
                <div className="overflow-x-auto rounded-lg border">
                    <Table>
                        <TableCaption className="sr-only">{t.boekingen.conceptsCaption}</TableCaption>
                        <TableHeader className="bg-muted">
                            <TableRow>
                                <TableHead scope="col">{t.common.description}</TableHead>
                                <TableHead scope="col" className="hidden sm:table-cell">
                                    {t.newBooking.kindLabel}
                                </TableHead>
                                <TableHead scope="col">{t.common.date}</TableHead>
                                <TableHead scope="col" className="text-right">
                                    {t.common.amount}
                                </TableHead>
                                <TableHead scope="col">
                                    <span className="sr-only">{t.common.actions}</span>
                                </TableHead>
                            </TableRow>
                        </TableHeader>
                        <TableBody>
                            {concepts.map((concept) => (
                                <TableRow key={concept.id}>
                                    <TableCell className="whitespace-normal">
                                        <div className="flex flex-wrap items-center gap-2">
                                            <Link
                                                href={open(concept)}
                                                className="font-medium underline-offset-4 hover:underline"
                                            >
                                                {concept.description ?? t.newBooking.kinds[concept.kind]}
                                            </Link>
                                            <Badge variant="outline">{t.boekingen.concept}</Badge>
                                        </div>
                                        <div className="text-muted-foreground">
                                            {t.boekingen.conceptSaved(date(concept.saved))}
                                        </div>
                                    </TableCell>
                                    <TableCell className="hidden sm:table-cell">
                                        {t.newBooking.kinds[concept.kind]}
                                    </TableCell>
                                    <TableCell className="tabular-nums">{concept.date && date(concept.date)}</TableCell>
                                    <TableCell className="text-right tabular-nums">
                                        {concept.cents === null ? '' : money(concept.cents)}
                                    </TableCell>
                                    <TableCell className={rowActionsCell}>
                                        <RowActions
                                            name={concept.description ?? t.newBooking.kinds[concept.kind]}
                                            actions={[
                                                {
                                                    label: t.common.open,
                                                    icon: FolderOpenIcon,
                                                    href: open(concept),
                                                },
                                                {
                                                    label: t.common.remove,
                                                    icon: Trash2Icon,
                                                    destructive: true,
                                                    onSelect: () =>
                                                        router.delete(`/boekingen/concepten/${concept.id}`, {
                                                            preserveScroll: true,
                                                        }),
                                                },
                                            ]}
                                        />
                                    </TableCell>
                                </TableRow>
                            ))}
                        </TableBody>
                    </Table>
                </div>
            )}
        </Page>
    );
}
