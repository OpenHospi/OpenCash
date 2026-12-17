// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, useForm } from '@inertiajs/react';
import { FileTextIcon, InfoIcon, PaperclipIcon, Undo2Icon } from 'lucide-react';
import { useState } from 'react';

import { type DocumentFile, DocumentPreview } from '@/components/document-preview';
import { FormDialog } from '@/components/form-dialog';
import { Page } from '@/components/page';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Empty, EmptyHeader, EmptyMedia, EmptyTitle } from '@/components/ui/empty';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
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
import { useFormat, useMessages, validationMessage } from '@/lang';

/** Another entry this one is tied to, by its number in its boekjaar. */
interface Linked {
    id: number;
    number: string;
}

interface Entry {
    id: number;
    number: string;
    date: string;
    description: string;
    postedBy: string;
    postedAt: string;
    /** Why it was corrected, on the reversal and the corrected entry. */
    reason: string | null;
    reverses: Linked | null;
    reversedBy: Linked | null;
    corrects: Linked | null;
    correctedBy: Linked | null;
    lines: {
        id: number;
        number: string;
        name: string;
        kostenplaats: string | null;
        subkostenplaats: string | null;
        debit: number;
        credit: number;
    }[];
    /** The total of either side, in cents. */
    total: number;
}

const BOEKINGEN = '/boekingen';

interface Props {
    canCorrect: boolean;
    canAddDocument: boolean;
    entry: Entry;
    /** The receipts and invoices of the entry. */
    documents: DocumentFile[];
    /** The documents still to link, which the entry may get. */
    unlinked: { value: string; label: string }[];
}

/**
 * Shows one posted entry: who posted it and when, its lines, its correction links (docs/ARCHITECTURE.md
 * 4.12) and its documents beside them (4.10).
 */
export default function Show({ canCorrect, canAddDocument, entry, documents, unlinked }: Props) {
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
                canCorrect && (
                    <Button nativeButton={false} render={<Link href={`${BOEKINGEN}/${entry.id}/correctie`} />}>
                        <Undo2Icon data-icon="inline-start" />
                        {t.boekingen.correct}
                    </Button>
                )
            }
        >
            <div className="grid grid-cols-1 items-start gap-6 lg:grid-cols-[minmax(0,3fr)_minmax(0,2fr)]">
                <div className="flex flex-col gap-6">
                    <dl className="grid gap-4 rounded-lg border p-4 sm:grid-cols-2">
                        <div>
                            <dt className="text-sm text-muted-foreground">{b.who}</dt>
                            <dd>{entry.postedBy}</dd>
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
                                            <span className="text-xs text-muted-foreground tabular-nums">
                                                {line.number}
                                            </span>{' '}
                                            {line.name}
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
                            documents.map((document) => <DocumentPreview key={document.id} document={document} />)
                        )}
                    </CardContent>
                </Card>
            </div>
        </Page>
    );
}

/** Adds a new file, or a document still to link, to the posted entry; it then stays with it. */
function AddDocument({ entry, unlinked }: { entry: number; unlinked: { value: string; label: string }[] }) {
    const t = useMessages();
    const d = t.documenten;
    const [open, setOpen] = useState(false);
    const form = useForm<{ files: File | null; document: string | null }>({ files: null, document: null });
    const error = form.errors.files ?? form.errors.document;
    form.transform((data) => Object.fromEntries(Object.entries(data).filter(([, value]) => value !== null)));

    return (
        <FormDialog
            open={open}
            onOpenChange={(next) => {
                setOpen(next);
                if (!next) form.reset();
            }}
            trigger={
                <Button variant="outline" size="sm">
                    <PaperclipIcon data-icon="inline-start" />
                    {d.add}
                </Button>
            }
            title={d.add}
            submit={d.add}
            onSubmit={() => form.post(`/boekingen/${entry}/documenten`, { onSuccess: () => setOpen(false) })}
        >
            <Field data-invalid={error ? true : undefined}>
                <FieldLabel htmlFor="add-file">{d.newFile}</FieldLabel>
                <Input
                    id="add-file"
                    type="file"
                    accept="image/jpeg,image/png,image/webp,application/pdf"
                    disabled={form.data.document !== null}
                    aria-invalid={error ? true : undefined}
                    onChange={(event) => form.setData('files', event.currentTarget.files?.item(0) ?? null)}
                />
                <FieldError>{error && validationMessage(t, error)}</FieldError>
            </Field>
            {unlinked.length > 0 && (
                <Field>
                    <FieldLabel htmlFor="add-document">{d.choose}</FieldLabel>
                    <Select
                        items={unlinked}
                        value={form.data.document}
                        onValueChange={(value: string | null) => form.setData('document', value)}
                    >
                        <SelectTrigger id="add-document" disabled={form.data.files !== null}>
                            <SelectValue />
                        </SelectTrigger>
                        <SelectContent>
                            {unlinked.map((item) => (
                                <SelectItem key={item.value} value={item.value}>
                                    {item.label}
                                </SelectItem>
                            ))}
                        </SelectContent>
                    </Select>
                </Field>
            )}
        </FormDialog>
    );
}
