// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { Link } from '@inertiajs/react';
import { FilePenLineIcon, FolderOpenIcon, Trash2Icon } from 'lucide-react';

import { Page } from '@/components/page';
import { RowActions, rowActionsCell } from '@/components/row-actions';
import { Badge } from '@/components/ui/badge';
import { Empty, EmptyHeader, EmptyMedia, EmptyTitle } from '@/components/ui/empty';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useFormat, useMessages } from '@/lang';
import type { Messages } from '@/lang/nl';

interface Concept {
    id: string;
    kind: keyof Messages['newBooking']['kinds'];
    saved: string;
    date: string;
    description: string;
    cents: number | null;
}

/** Lists the signed-in person's own concepts; each opens its form again. */
export default function Concepten({ concepts }: { concepts: Concept[] }) {
    const t = useMessages();
    const { date, money } = useFormat();

    return (
        <Page
            title={t.navigation.concepten}
            crumbs={[{ label: t.navigation.boekingen, href: '/_fixtures/boekingen' }]}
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
                                                href={`/_fixtures/boekingen/nieuw?concept=${concept.id}`}
                                                className="font-medium underline-offset-4 hover:underline"
                                            >
                                                {concept.description}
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
                                    <TableCell className="tabular-nums">{date(concept.date)}</TableCell>
                                    <TableCell className="text-right tabular-nums">
                                        {concept.cents === null ? '' : money(concept.cents)}
                                    </TableCell>
                                    <TableCell className={rowActionsCell}>
                                        <RowActions
                                            name={concept.description}
                                            actions={[
                                                {
                                                    label: t.common.open,
                                                    icon: FolderOpenIcon,
                                                    href: `/_fixtures/boekingen/nieuw?concept=${concept.id}`,
                                                },
                                                {
                                                    label: t.common.remove,
                                                    icon: Trash2Icon,
                                                    destructive: true,
                                                    onSelect: () => undefined,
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
