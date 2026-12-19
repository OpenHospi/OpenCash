// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link } from '@inertiajs/react';
import { ContactIcon, PlusIcon } from 'lucide-react';

import { Page } from '@/components/page';
import { type RelatieKind, RelatieDialog } from '@/components/relatie-dialog';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Empty, EmptyHeader, EmptyMedia, EmptyTitle } from '@/components/ui/empty';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useFormat, useMessages } from '@/lang';

/** What a relatie owes the vereniging and what the vereniging owes it, in cents. */
export interface Open {
    receivable: number;
    payable: number;
}

/** A relatie with its open items today. */
interface Listed extends Open {
    id: number;
    name: string;
    kind: RelatieKind;
    inactive: boolean;
}

interface Props {
    relaties: Listed[];
    /** The open items of the lines without a relatie, when any. */
    overig: Open | null;
    canConfigure: boolean;
}

/** Lists the members, suppliers and sponsors with what each owes and is owed today (#973). */
export default function Index({ relaties, overig, canConfigure }: Props) {
    const t = useMessages();
    const r = t.relaties;
    const { money } = useFormat();
    const amount = (cents: number) => (cents === 0 ? '' : money(cents));

    return (
        <Page
            title={t.navigation.relaties}
            action={
                canConfigure && (
                    <RelatieDialog
                        trigger={
                            <Button>
                                <PlusIcon data-icon="inline-start" />
                                {r.add}
                            </Button>
                        }
                    />
                )
            }
        >
            {relaties.length === 0 && overig === null ? (
                <Empty className="border border-dashed">
                    <EmptyHeader>
                        <EmptyMedia variant="icon">
                            <ContactIcon />
                        </EmptyMedia>
                        <EmptyTitle>{r.none}</EmptyTitle>
                    </EmptyHeader>
                </Empty>
            ) : (
                <div className="overflow-x-auto rounded-lg border">
                    <Table>
                        <TableCaption className="sr-only">{t.navigation.relaties}</TableCaption>
                        <TableHeader className="bg-muted">
                            <TableRow>
                                <TableHead scope="col">{r.name}</TableHead>
                                <TableHead scope="col" className="hidden sm:table-cell">
                                    {r.kind}
                                </TableHead>
                                <TableHead scope="col" className="text-right">
                                    {r.receivable}
                                </TableHead>
                                <TableHead scope="col" className="text-right">
                                    {r.payable}
                                </TableHead>
                            </TableRow>
                        </TableHeader>
                        <TableBody>
                            {relaties.map((relatie) => (
                                <TableRow key={relatie.id}>
                                    <TableCell className="whitespace-normal">
                                        <div className="flex flex-wrap items-center gap-2">
                                            <Link
                                                href={`/relaties/${relatie.id}`}
                                                className="font-medium underline-offset-4 hover:underline"
                                            >
                                                {relatie.name}
                                            </Link>
                                            {relatie.inactive && <Badge variant="outline">{r.inactive}</Badge>}
                                        </div>
                                    </TableCell>
                                    <TableCell className="hidden sm:table-cell">{r.kinds[relatie.kind]}</TableCell>
                                    <TableCell className="text-right tabular-nums">
                                        {amount(relatie.receivable)}
                                    </TableCell>
                                    <TableCell className="text-right tabular-nums">{amount(relatie.payable)}</TableCell>
                                </TableRow>
                            ))}
                            {overig && (
                                <TableRow>
                                    <TableCell className="text-muted-foreground">{r.overig}</TableCell>
                                    <TableCell className="hidden sm:table-cell" />
                                    <TableCell className="text-right tabular-nums">
                                        {amount(overig.receivable)}
                                    </TableCell>
                                    <TableCell className="text-right tabular-nums">{amount(overig.payable)}</TableCell>
                                </TableRow>
                            )}
                        </TableBody>
                    </Table>
                </div>
            )}
        </Page>
    );
}
