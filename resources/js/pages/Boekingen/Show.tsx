// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link } from '@inertiajs/react';
import { CopyIcon, FileTextIcon, InfoIcon, PackagePlusIcon, Undo2Icon } from 'lucide-react';

import { AccountLink } from '@/components/account-link';
import { AddDocument } from '@/components/add-document';
import { type DocumentFile, DocumentPreview } from '@/components/document-preview';
import { type AssetLine, MakeAssetDialog } from '@/components/make-asset-dialog';
import { RedactDialog, type Redacted } from '@/components/redact-dialog';
import type { Numbered } from '@/components/numbered-select';
import { Page } from '@/components/page';
import { Button, buttonVariants } from '@/components/ui/button';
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
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip';
import { useFormat, useMessages } from '@/lang';

/** Another entry this one is tied to, by its number in its boekjaar. */
interface Linked {
    id: number;
    number: string;
}

interface Entry {
    id: number;
    number: string;
    boekjaar: number;
    date: string;
    description: string;
    postedBy: string;
    postedAt: string;
    /** The rule that posted the entry without a click; `postedBy` turned it on. */
    automatic: 'mollie_day' | 'mollie_settlement' | 'mollie_invoice' | null;
    /** The name of the MCP client the entry was posted through; text the client gave. */
    via: string | null;
    /** Why it was corrected, on the reversal and the corrected entry. */
    reason: string | null;
    reverses: Linked | null;
    reversedBy: Linked | null;
    corrects: Linked | null;
    correctedBy: Linked | null;
    lines: {
        id: number;
        /** The ledger account of the line. */
        account: number;
        number: string;
        name: string;
        kostenplaats: string | null;
        subkostenplaats: string | null;
        debit: number;
        credit: number;
        /** On an asset account: the asset made of the line, or what a new one takes from it. */
        asset:
            | (Omit<AssetLine, 'line'> & {
                  id: number | null;
              })
            | null;
    }[];
    /** The total of either side, in cents. */
    total: number;
}

const BOEKINGEN = '/boekingen';

interface Props {
    canCorrect: boolean;
    /** Whether the person may book, so Kopiëren opens the form filled in with this entry. */
    canCopy: boolean;
    canAddDocument: boolean;
    /** Whether the person may take a personal-data item out of the entry or its documents. */
    canRedact: boolean;
    /** The items taken out before. */
    redacted: Redacted[];
    entry: Entry;
    /** The receipts and invoices of the entry. */
    documents: (DocumentFile & { filePages: number; counterparty: boolean })[];
    /** The documents still to link, which the entry may get. */
    unlinked: { value: string; label: string }[];
    /** The active kostenplaatsen, for an asset made of a line. */
    kostenplaatsen: Numbered[];
    assetLife: number | null;
}

/**
 * Shows one posted entry: who posted it and when, its lines, its correction links (docs/ARCHITECTURE.md
 * 4.12) and its documents beside them (4.10).
 */
export default function Show({
    canCorrect,
    canCopy,
    canAddDocument,
    canRedact,
    redacted,
    entry,
    documents,
    unlinked,
    kostenplaatsen,
    assetLife,
}: Props) {
    const t = useMessages();
    const { date, dateTime, money } = useFormat();
    const b = t.boeking;
    const links: [string, Linked | null][] = [
        [b.reverses, entry.reverses],
        [b.reversedBy, entry.reversedBy],
        [b.corrects, entry.corrects],
        [b.correctedBy, entry.correctedBy],
    ];

    return (
        <Page
            title={b.title(entry.number)}
            crumbs={[{ label: t.navigation.boekingen, href: BOEKINGEN }]}
            line={`${date(entry.date)} · ${entry.description}`}
            action={
                (canCopy || canCorrect || canRedact) && (
                    <div className="flex flex-wrap gap-2">
                        {canRedact && (
                            <RedactDialog
                                entry={entry.id}
                                hasReason={entry.reason !== null}
                                documents={documents}
                                redacted={redacted}
                            />
                        )}
                        {canCopy && (
                            <Link
                                href={`${BOEKINGEN}/nieuw?copy=${entry.id}`}
                                className={buttonVariants({ variant: 'outline' })}
                            >
                                <CopyIcon data-icon="inline-start" />
                                {t.boekingen.copy}
                            </Link>
                        )}
                        {canCorrect && (
                            <Link href={`${BOEKINGEN}/${entry.id}/correctie`} className={buttonVariants()}>
                                <Undo2Icon data-icon="inline-start" />
                                {t.boekingen.correct}
                            </Link>
                        )}
                    </div>
                )
            }
        >
            <div className="grid grid-cols-1 items-start gap-6 lg:grid-cols-[minmax(0,3fr)_minmax(0,2fr)]">
                <div className="flex flex-col gap-6">
                    <dl className="grid gap-4 rounded-lg border p-4 sm:grid-cols-2">
                        <div>
                            <dt className="text-sm text-muted-foreground">{b.who}</dt>
                            <dd>{entry.automatic ? b.automatic : entry.postedBy}</dd>
                            {entry.automatic && (
                                <dd className="text-sm text-muted-foreground">
                                    {b.rule(b.rules[entry.automatic], entry.postedBy)}
                                </dd>
                            )}
                            {entry.via && <dd className="text-sm text-muted-foreground">{b.via(entry.via)}</dd>}
                        </div>
                        <div>
                            <dt className="text-sm text-muted-foreground">{b.when}</dt>
                            <dd className="tabular-nums">{dateTime(entry.postedAt)}</dd>
                        </div>
                        {entry.reason && (
                            <div className="sm:col-span-2">
                                <dt className="text-sm text-muted-foreground">{t.boekingen.reason}</dt>
                                <dd>{entry.reason}</dd>
                            </div>
                        )}
                        {links.map(
                            ([label, linked]) =>
                                linked && (
                                    <div key={label}>
                                        <dt className="text-sm text-muted-foreground">{label}</dt>
                                        <dd>
                                            <Link
                                                href={`${BOEKINGEN}/${linked.id}`}
                                                className="font-medium underline underline-offset-4"
                                            >
                                                {linked.number}
                                            </Link>
                                        </dd>
                                    </div>
                                ),
                        )}
                    </dl>
                    <div className="overflow-x-auto rounded-lg border">
                        <Table>
                            <TableCaption className="sr-only">{b.caption}</TableCaption>
                            <TableHeader className="bg-muted">
                                <TableRow>
                                    <TableHead scope="col">{t.rapporten.account}</TableHead>
                                    <TableHead scope="col" className="hidden sm:table-cell">
                                        {t.common.kostenplaats}
                                    </TableHead>
                                    <TableHead scope="col" className="text-right">
                                        <span className="inline-flex items-center gap-1">
                                            {t.rapporten.debit}
                                            <Tooltip>
                                                <TooltipTrigger
                                                    render={
                                                        <Button
                                                            variant="ghost"
                                                            size="icon-xs"
                                                            aria-label={b.debitWhy}
                                                        />
                                                    }
                                                >
                                                    <InfoIcon />
                                                </TooltipTrigger>
                                                <TooltipContent>{b.debitWhy}</TooltipContent>
                                            </Tooltip>
                                        </span>
                                    </TableHead>
                                    <TableHead scope="col" className="text-right">
                                        {t.rapporten.credit}
                                    </TableHead>
                                </TableRow>
                            </TableHeader>
                            <TableBody>
                                {entry.lines.map((line) => (
                                    <TableRow key={line.id}>
                                        <TableHead scope="row" className="font-normal whitespace-normal">
                                            <AccountLink
                                                number={line.number}
                                                name={line.name}
                                                href={`/rapporten/grootboek/${line.account}?boekjaar=${entry.boekjaar}`}
                                            />
                                            {line.asset && (
                                                <div className="mt-1">
                                                    {line.asset.id !== null ? (
                                                        <Link
                                                            href="/vaste-activa"
                                                            className={buttonVariants({
                                                                variant: 'link',
                                                                size: 'sm',
                                                                className: 'h-auto px-0',
                                                            })}
                                                        >
                                                            {t.vasteActiva.view}
                                                        </Link>
                                                    ) : (
                                                        canCorrect && (
                                                            <MakeAssetDialog
                                                                line={{ ...line.asset, line: line.id }}
                                                                kostenplaatsen={kostenplaatsen}
                                                                life={assetLife}
                                                                trigger={
                                                                    <Button
                                                                        variant="outline"
                                                                        size="sm"
                                                                        aria-label={t.vasteActiva.makeOf(
                                                                            `${line.number} ${line.name}`,
                                                                        )}
                                                                    >
                                                                        <PackagePlusIcon data-icon="inline-start" />
                                                                        {t.vasteActiva.make}
                                                                    </Button>
                                                                }
                                                            />
                                                        )
                                                    )}
                                                </div>
                                            )}
                                        </TableHead>
                                        <TableCell className="hidden whitespace-normal sm:table-cell">
                                            {line.kostenplaats ?? ''}
                                            {line.subkostenplaats && (
                                                <div className="text-muted-foreground">{line.subkostenplaats}</div>
                                            )}
                                        </TableCell>
                                        <TableCell className="text-right tabular-nums">
                                            {line.debit ? money(line.debit) : ''}
                                        </TableCell>
                                        <TableCell className="text-right tabular-nums">
                                            {line.credit ? money(line.credit) : ''}
                                        </TableCell>
                                    </TableRow>
                                ))}
                            </TableBody>
                            <TableFooter>
                                <TableRow>
                                    <TableHead scope="row">{t.common.total}</TableHead>
                                    <TableCell className="hidden sm:table-cell" />
                                    <TableCell className="text-right tabular-nums">{money(entry.total)}</TableCell>
                                    <TableCell className="text-right tabular-nums">{money(entry.total)}</TableCell>
                                </TableRow>
                            </TableFooter>
                        </Table>
                    </div>
                </div>
                <Card>
                    <CardHeader className="flex flex-row items-center justify-between gap-2">
                        <CardTitle>{b.document}</CardTitle>
                        {canAddDocument && <AddDocument entry={entry.id} unlinked={unlinked} />}
                    </CardHeader>
                    <CardContent className="flex flex-col gap-6">
                        {documents.length === 0 ? (
                            <Empty>
                                <EmptyHeader>
                                    <EmptyMedia variant="icon">
                                        <FileTextIcon />
                                    </EmptyMedia>
                                    <EmptyTitle>{t.boekingen.noDocument}</EmptyTitle>
                                </EmptyHeader>
                            </Empty>
                        ) : (
                            documents.map((document) => (
                                <div key={document.id} className="flex flex-col gap-2">
                                    <p className="text-sm font-medium wrap-anywhere">{document.name}</p>
                                    <DocumentPreview document={document} />
                                </div>
                            ))
                        )}
                    </CardContent>
                </Card>
            </div>
        </Page>
    );
}
