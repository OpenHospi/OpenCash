// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { CheckIcon, FileTextIcon, XIcon } from 'lucide-react';

import papierhandel from './bon.svg';
import supermarkt from './bon-supermarkt.svg';
import { type DeclaratieStatus, StatusBadge } from '@/components/declaratie-status';
import { FormDialog } from '@/components/form-dialog';
import { Page } from '@/components/page';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Empty, EmptyHeader, EmptyMedia, EmptyTitle } from '@/components/ui/empty';
import { Field, FieldLabel } from '@/components/ui/field';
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
import { Textarea } from '@/components/ui/textarea';
import { useFormat, useMessages } from '@/lang';

const images = { papierhandel, supermarkt };

interface Declaratie {
    id: number;
    description: string;
    status: DeclaratieStatus;
    by: string;
    at: string;
    /** The IBAN with only its country, check digits and last four digits; the server masks it. */
    iban: { shown: string; end: string };
    total: number;
    lines: { category: string; commissie: string; cents: number }[];
    history: { status: DeclaratieStatus; at: string; by: string; reason?: string }[];
    receipt: { name: string; image: keyof typeof images | null } | null;
}

/** Shows one declaratie: its status, lines and history beside the receipt, with the review actions when the server allows them. */
export default function DeclaratiePage({ canReview, declaratie }: { canReview: boolean; declaratie: Declaratie }) {
    const t = useMessages();
    const d = t.declaraties;
    const { dateTime, money } = useFormat();
    const { receipt } = declaratie;

    return (
        <Page
            title={d.title(declaratie.id)}
            crumbs={[{ label: t.navigation.declaraties, href: '/_fixtures/declaraties' }]}
            line={declaratie.description}
            action={
                canReview && (
                    <div className="flex flex-wrap gap-2">
                        <Button>
                            <CheckIcon data-icon="inline-start" />
                            <span className="sr-only sm:not-sr-only">{d.approve}</span>
                        </Button>
                        <FormDialog
                            trigger={
                                <Button variant="outline">
                                    <XIcon data-icon="inline-start" />
                                    <span className="sr-only sm:not-sr-only">{d.reject}</span>
                                </Button>
                            }
                            title={d.rejectTitle}
                            submit={d.reject}
                        >
                            <Field>
                                <FieldLabel htmlFor="reject-reason">{d.reason}</FieldLabel>
                                <Textarea id="reject-reason" required />
                            </Field>
                        </FormDialog>
                    </div>
                )
            }
        >
            <div className="grid grid-cols-1 items-start gap-6 lg:grid-cols-[minmax(0,3fr)_minmax(0,2fr)]">
                <div className="flex flex-col gap-6">
                    <dl className="grid gap-4 rounded-lg border p-4 sm:grid-cols-2">
                        <div>
                            <dt className="text-sm text-muted-foreground">{t.common.status}</dt>
                            <dd>
                                <StatusBadge status={declaratie.status} />
                            </dd>
                        </div>
                        <div>
                            <dt className="text-sm text-muted-foreground">{d.person}</dt>
                            <dd>{declaratie.by}</dd>
                        </div>
                        <div>
                            <dt className="text-sm text-muted-foreground">{d.submittedAt}</dt>
                            <dd className="tabular-nums">{dateTime(declaratie.at)}</dd>
                        </div>
                        <div>
                            <dt className="text-sm text-muted-foreground">{d.iban}</dt>
                            <dd className="tabular-nums">
                                <span aria-hidden>{declaratie.iban.shown}</span>
                                <span className="sr-only">{d.ibanEnding(declaratie.iban.end)}</span>
                            </dd>
                        </div>
                    </dl>
                    <div className="overflow-x-auto rounded-lg border">
                        <Table>
                            <TableCaption className="sr-only">{d.lines}</TableCaption>
                            <TableHeader className="bg-muted">
                                <TableRow>
                                    <TableHead scope="col">{t.newBooking.category}</TableHead>
                                    <TableHead scope="col" className="hidden sm:table-cell">
                                        {t.common.commissie}
                                    </TableHead>
                                    <TableHead scope="col" className="text-right">
                                        {t.common.amount}
                                    </TableHead>
                                </TableRow>
                            </TableHeader>
                            <TableBody>
                                {declaratie.lines.map((line) => (
                                    <TableRow key={`${line.category}-${line.commissie}`}>
                                        <TableCell className="whitespace-normal">
                                            {line.category}
                                            <div className="text-sm text-muted-foreground sm:hidden">
                                                {line.commissie}
                                            </div>
                                        </TableCell>
                                        <TableCell className="hidden sm:table-cell">{line.commissie}</TableCell>
                                        <TableCell className="text-right tabular-nums">{money(line.cents)}</TableCell>
                                    </TableRow>
                                ))}
                            </TableBody>
                            <TableFooter>
                                <TableRow>
                                    <TableHead scope="row">{t.common.total}</TableHead>
                                    <TableCell className="hidden sm:table-cell" />
                                    <TableCell className="text-right tabular-nums">{money(declaratie.total)}</TableCell>
                                </TableRow>
                            </TableFooter>
                        </Table>
                    </div>
                    <section aria-labelledby="history" className="flex flex-col gap-3">
                        <h2 id="history" className="font-medium">
                            {d.history}
                        </h2>
                        <ol className="flex flex-col gap-3 border-l pl-4">
                            {declaratie.history.map((step) => (
                                <li key={`${step.status}-${step.at}`} className="flex flex-col gap-1">
                                    <span className="flex flex-wrap items-center gap-2">
                                        <StatusBadge status={step.status} />
                                        <span className="text-sm text-muted-foreground tabular-nums">
                                            {dateTime(step.at)} · {d.by(step.by)}
                                        </span>
                                    </span>
                                    {step.reason && (
                                        <span>
                                            {d.reason}: {step.reason}
                                        </span>
                                    )}
                                </li>
                            ))}
                        </ol>
                    </section>
                </div>
                <Card>
                    <CardHeader>
                        <CardTitle className="flex items-center justify-between gap-2">
                            {d.receipt}
                            {receipt && (
                                <Badge variant="outline" className="truncate font-normal">
                                    {receipt.name}
                                </Badge>
                            )}
                        </CardTitle>
                    </CardHeader>
                    <CardContent>
                        {receipt?.image ? (
                            <img
                                src={images[receipt.image]}
                                alt={d.receiptOf(declaratie.description)}
                                className="w-full rounded-md border"
                            />
                        ) : (
                            <Empty>
                                <EmptyHeader>
                                    <EmptyMedia variant="icon">
                                        <FileTextIcon />
                                    </EmptyMedia>
                                    <EmptyTitle>{receipt ? d.noPreview : d.noReceipt}</EmptyTitle>
                                </EmptyHeader>
                            </Empty>
                        )}
                    </CardContent>
                </Card>
            </div>
        </Page>
    );
}
