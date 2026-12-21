// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { FileTextIcon, TriangleAlertIcon } from 'lucide-react';

import { type Assessment, type Choices, DeclaratieReview, type Kind } from '@/components/declaratie-review';
import { type DeclaratieStatus, StatusBadge } from '@/components/declaratie-status';
import { Page } from '@/components/page';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Empty, EmptyHeader, EmptyMedia, EmptyTitle } from '@/components/ui/empty';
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

interface Declaratie {
    id: number;
    description: string;
    status: DeclaratieStatus;
    by: string;
    at: string;
    date: string;
    total: number;
    kind: Kind | null;
    /** Whoever reads every declaratie sees that the submitter used this IBAN for the first time. */
    newIban: boolean;
    /** Why the member handed it in past the deadline; null when it came on time. */
    lateReason: string | null;
    /** The IBAN in full with its holder for whoever reads every declaratie, else only its last digits. */
    iban: { shown: string; holder: string } | { shown: string; end: string } | null;
    lines: { category: string; kostenplaats: string | null; cents: number }[];
    history: { status: DeclaratieStatus; at: string; by: string; reason?: string | null }[];
    receipt: { name: string; pages: string[] } | null;
}

/** What the review chooses from, with what it needs for this declaratie. */
type Review = Choices & { assessment: Assessment };

const DECLARATIES = '/declaraties';

/** Shows one declaratie: its status, lines and history beside the receipt, with the review actions when the server allows them. */
export default function DeclaratiePage({ review, declaratie }: { review: Review | null; declaratie: Declaratie }) {
    const t = useMessages();
    const d = t.declaraties;
    const { date, dateTime, money } = useFormat();
    const { receipt, iban } = declaratie;

    return (
        <Page
            title={d.title(declaratie.id)}
            crumbs={[{ label: t.navigation.declaraties, href: DECLARATIES }]}
            line={declaratie.description}
        >
            <div className="grid grid-cols-1 items-start gap-6 lg:grid-cols-[minmax(0,3fr)_minmax(0,2fr)]">
                <div className="flex flex-col gap-6">
                    {review && (
                        <section aria-labelledby="review" className="flex flex-col gap-3 rounded-lg border p-4">
                            <h2 id="review" className="font-medium">
                                {t.navigation.beoordelen}
                            </h2>
                            <DeclaratieReview
                                id={declaratie.id}
                                total={declaratie.total}
                                choices={review}
                                assessment={review.assessment}
                            />
                        </section>
                    )}
                    {declaratie.lateReason && (
                        <Alert>
                            <TriangleAlertIcon />
                            <AlertTitle>{d.late}</AlertTitle>
                            <AlertDescription>
                                {d.reason}: {declaratie.lateReason}
                            </AlertDescription>
                        </Alert>
                    )}
                    {declaratie.newIban && (
                        <Alert>
                            <TriangleAlertIcon />
                            <AlertTitle>{d.newIban}</AlertTitle>
                            <AlertDescription>{d.newIbanLine}</AlertDescription>
                        </Alert>
                    )}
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
                            <dt className="text-sm text-muted-foreground">{d.date}</dt>
                            <dd className="tabular-nums">{date(declaratie.date)}</dd>
                        </div>
                        <div>
                            <dt className="text-sm text-muted-foreground">{d.amount}</dt>
                            <dd className="tabular-nums">{money(declaratie.total)}</dd>
                        </div>
                        {iban && (
                            <div>
                                <dt className="text-sm text-muted-foreground">{d.iban}</dt>
                                {'holder' in iban ? (
                                    <dd className="tabular-nums">
                                        <span className="whitespace-nowrap">{iban.shown}</span>
                                        <div className="text-muted-foreground">{iban.holder}</div>
                                    </dd>
                                ) : (
                                    <dd className="tabular-nums">
                                        <span aria-hidden className="whitespace-nowrap">
                                            {iban.shown}
                                        </span>
                                        <span className="sr-only">{d.ibanEnding(iban.end)}</span>
                                    </dd>
                                )}
                            </div>
                        )}
                        {declaratie.kind && (
                            <div>
                                <dt className="text-sm text-muted-foreground">{d.kind}</dt>
                                <dd>{d.kinds[declaratie.kind]}</dd>
                            </div>
                        )}
                    </dl>
                    {declaratie.lines.length > 0 && (
                        <div className="overflow-x-auto rounded-lg border">
                            <Table>
                                <TableCaption className="sr-only">{d.lines}</TableCaption>
                                <TableHeader className="bg-muted">
                                    <TableRow>
                                        <TableHead scope="col">{t.newBooking.category}</TableHead>
                                        <TableHead scope="col" className="hidden sm:table-cell">
                                            {t.common.kostenplaats}
                                        </TableHead>
                                        <TableHead scope="col" className="text-right">
                                            {t.common.amount}
                                        </TableHead>
                                    </TableRow>
                                </TableHeader>
                                <TableBody>
                                    {declaratie.lines.map((line) => (
                                        <TableRow key={`${line.category}-${line.kostenplaats}-${line.cents}`}>
                                            <TableCell className="whitespace-normal">
                                                {line.category}
                                                <div className="text-sm text-muted-foreground sm:hidden">
                                                    {line.kostenplaats}
                                                </div>
                                            </TableCell>
                                            <TableCell className="hidden sm:table-cell">{line.kostenplaats}</TableCell>
                                            <TableCell className="text-right tabular-nums">
                                                {money(line.cents)}
                                            </TableCell>
                                        </TableRow>
                                    ))}
                                </TableBody>
                                <TableFooter>
                                    <TableRow>
                                        <TableHead scope="row">{t.common.total}</TableHead>
                                        <TableCell className="hidden sm:table-cell" />
                                        <TableCell className="text-right tabular-nums">
                                            {money(declaratie.total)}
                                        </TableCell>
                                    </TableRow>
                                </TableFooter>
                            </Table>
                        </div>
                    )}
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
                    <CardContent className="flex flex-col gap-4">
                        {receipt && receipt.pages.length > 0 ? (
                            receipt.pages.map((src, index) => (
                                <img
                                    key={src}
                                    src={src}
                                    alt={d.receiptPage(declaratie.description, index + 1)}
                                    className="w-full rounded-md border"
                                />
                            ))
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
