// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link } from '@inertiajs/react';
import {
    ArrowRightLeftIcon,
    CircleAlertIcon,
    CircleCheckIcon,
    FileDownIcon,
    FileTextIcon,
    PackagePlusIcon,
    ScaleIcon,
} from 'lucide-react';
import { useState } from 'react';

import { type AccountKind, AccountLink, KindBadge } from '@/components/account-link';
import { AddDocument } from '@/components/add-document';
import { AmountInput } from '@/components/AmountInput';
import { type DocumentFile, DocumentPreview } from '@/components/document-preview';
import { type AssetLine, MakeAssetDialog } from '@/components/make-asset-dialog';
import type { Numbered } from '@/components/numbered-select';
import { Page } from '@/components/page';
import { type Xaf, XafMapping, XafUpload } from '@/components/xaf-import';
import { Alert, AlertAction, AlertDescription, AlertTitle } from '@/components/ui/alert';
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
import { useFormat, useMessages, validationMessage } from '@/lang';
import { cn } from 'cn';
import { Form } from '@/lib/form';

interface Saldo {
    account: number;
    number: string;
    name: string;
    kind: AccountKind;
    /** The account stands on the credit side by nature. */
    credit: boolean;
    /** The saldo on the account's own side, negative on the other side. */
    cents: number;
}

interface Props {
    boekjaar: { id: number; label: string; date: string };
    /** The posted opening entry. */
    entry: { id: number; number: string } | null;
    /** The penningmeester may enter the beginbalans: none is posted and the boekjaar is open. */
    canEnter: boolean;
    /** The penningmeester may still switch with an XAF file: the first boekjaar is open and has no entry. */
    canImportXaf: boolean;
    /** The penningmeester may add the source document, such as the signed balans of the year before. */
    canAddDocument: boolean;
    /** The documents of the opening entry. */
    documents: DocumentFile[];
    saldi: Saldo[];
    /** The debit total of the posted opening entry, which equals its credit total. */
    total: number | null;
    /** The debit lines on an asset account, with the number of assets made of each. */
    assetLines: (AssetLine & { account: string; assets: number })[];
    kostenplaatsen: Numbered[];
    assetLife: number | null;
    /** The XAF of the boekjaar before: its mapping while it waits, or the year it came from once posted. */
    xaf: Xaf | null;
}

/** Sums the typed saldi on the debit and the credit side, a guide while typing; the server checks the balance. */
function totals(saldi: Saldo[], cents: (saldo: Saldo) => number) {
    let debit = 0;
    let credit = 0;
    for (const saldo of saldi) {
        const signed = saldo.credit ? -cents(saldo) : cents(saldo);
        if (signed > 0) {
            debit += signed;
        } else {
            credit -= signed;
        }
    }
    return { debit, credit };
}

/** Takes one start saldo per balans account of the first boekjaar, posted as one opening entry. */
export default function Show({
    boekjaar,
    entry,
    canEnter,
    canImportXaf,
    canAddDocument,
    documents,
    saldi,
    total: posted,
    assetLines,
    kostenplaatsen,
    assetLife,
    xaf,
}: Props) {
    const t = useMessages();
    const b = t.beginbalans;
    const { money, date } = useFormat();
    const [typed, setTyped] = useState<Record<number, number>>({});
    const total = canEnter
        ? totals(saldi, (saldo) => typed[saldo.account] ?? 0)
        : { debit: posted ?? 0, credit: posted ?? 0 };
    const balanced = total.debit === total.credit && total.debit > 0;
    const grootboek = (account: number) => `/rapporten/grootboek/${account}?boekjaar=${boekjaar.id}`;

    return (
        <Page
            title={`${t.navigation.beginbalans} ${boekjaar.label}`}
            crumbs={[{ label: t.navigation.boekingen, href: '/boekingen' }]}
            line={
                entry ? (
                    <Link href={`/boekingen/${entry.id}`} className="underline underline-offset-4">
                        {b.entry(entry.number)}
                    </Link>
                ) : canEnter ? (
                    `${b.line} ${date(boekjaar.date)}`
                ) : undefined
            }
        >
            {canImportXaf && !xaf && (
                <Alert variant="attention" className="max-w-4xl">
                    <ArrowRightLeftIcon />
                    <AlertTitle>{t.aanDeSlag.items.overstap}</AlertTitle>
                    <AlertDescription>{t.aanDeSlag.hints.overstap}</AlertDescription>
                    <AlertAction>
                        <XafUpload />
                    </AlertAction>
                </Alert>
            )}
            {canEnter && xaf?.rows ? (
                <XafMapping xaf={xaf} />
            ) : !entry && !canEnter ? (
                <Empty className="border border-dashed">
                    <EmptyHeader>
                        <EmptyMedia variant="icon">
                            <ScaleIcon />
                        </EmptyMedia>
                        <EmptyTitle>{b.none}</EmptyTitle>
                    </EmptyHeader>
                </Empty>
            ) : (
                <Form action="/beginbalans" method="post" className="flex max-w-4xl flex-col gap-4">
                    {({ errors, processing }) => {
                        const error = (field: string) => {
                            const key = errors[field];
                            return key === undefined ? undefined : validationMessage(t, key);
                        };
                        return (
                            <>
                                <div className="overflow-x-auto rounded-lg border">
                                    <Table>
                                        <TableCaption className="sr-only">{b.caption(boekjaar.label)}</TableCaption>
                                        <TableHeader className="bg-muted">
                                            <TableRow>
                                                <TableHead scope="col">{t.rapporten.account}</TableHead>
                                                <TableHead scope="col" className="hidden md:table-cell">
                                                    {t.rapporten.kind}
                                                </TableHead>
                                                <TableHead scope="col" className="w-36 text-right sm:w-44">
                                                    {b.start}
                                                </TableHead>
                                            </TableRow>
                                        </TableHeader>
                                        <TableBody>
                                            {saldi.map((saldo, index) => (
                                                <TableRow key={saldo.account}>
                                                    <TableHead scope="row" className="font-normal whitespace-normal">
                                                        <AccountLink
                                                            number={saldo.number}
                                                            name={saldo.name}
                                                            href={grootboek(saldo.account)}
                                                        />
                                                    </TableHead>
                                                    <TableCell className="hidden md:table-cell">
                                                        <KindBadge kind={saldo.kind} />
                                                    </TableCell>
                                                    <TableCell className="text-right tabular-nums">
                                                        {canEnter ? (
                                                            <>
                                                                <input
                                                                    type="hidden"
                                                                    name={`saldi[${index}][account]`}
                                                                    value={saldo.account}
                                                                />
                                                                <AmountInput
                                                                    name={`saldi[${index}][cents]`}
                                                                    label={`${b.start} ${saldo.number} ${saldo.name}`}
                                                                    labelClassName="sr-only"
                                                                    required={false}
                                                                    signed
                                                                    error={
                                                                        error(`saldi.${index}.cents`) ??
                                                                        error(`saldi.${index}.account`)
                                                                    }
                                                                    onCents={(value) =>
                                                                        setTyped((current) => ({
                                                                            ...current,
                                                                            [saldo.account]: value ?? 0,
                                                                        }))
                                                                    }
                                                                />
                                                            </>
                                                        ) : (
                                                            money(saldo.cents)
                                                        )}
                                                    </TableCell>
                                                </TableRow>
                                            ))}
                                        </TableBody>
                                        <TableFooter>
                                            <TableRow>
                                                <TableHead scope="row">{t.common.total}</TableHead>
                                                <TableCell className="hidden md:table-cell" />
                                                <TableCell className="text-right whitespace-normal tabular-nums">
                                                    <span className="inline-block">
                                                        {t.rapporten.debit} {money(total.debit)}
                                                    </span>{' '}
                                                    <span className="inline-block">
                                                        {t.rapporten.credit} {money(total.credit)}
                                                    </span>
                                                </TableCell>
                                            </TableRow>
                                        </TableFooter>
                                    </Table>
                                </div>
                                {canEnter && (
                                    <div className="flex flex-wrap items-center gap-4">
                                        <Button type="submit" disabled={!balanced || processing}>
                                            {t.newBooking.book}
                                        </Button>
                                        <p
                                            aria-live="polite"
                                            className={cn(
                                                'flex items-center gap-2 font-medium tabular-nums',
                                                !balanced && 'text-muted-foreground',
                                            )}
                                        >
                                            {balanced ? (
                                                <>
                                                    <CircleCheckIcon aria-hidden className="size-4 text-primary" />
                                                    {t.newBooking.balanced}
                                                </>
                                            ) : (
                                                // Nothing filled in yet is no difference to point at.
                                                total.debit + total.credit > 0 && (
                                                    <>
                                                        <CircleAlertIcon aria-hidden className="size-4" />
                                                        {t.newBooking.differenceOf(
                                                            money(Math.abs(total.debit - total.credit)),
                                                        )}
                                                    </>
                                                )
                                            )}
                                        </p>
                                        {error('saldi') && <p className="text-sm text-destructive">{error('saldi')}</p>}
                                    </div>
                                )}
                            </>
                        );
                    }}
                </Form>
            )}
            {assetLines.length > 0 && (
                <Card className="max-w-4xl">
                    <CardHeader>
                        <CardTitle>
                            <h2>{t.navigation.vasteActiva}</h2>
                        </CardTitle>
                    </CardHeader>
                    <CardContent>
                        <ul className="grid gap-3">
                            {assetLines.map((line) => (
                                <li key={line.line} className="flex flex-wrap items-center gap-x-3 gap-y-1">
                                    <span>{line.account}</span>
                                    <span className="tabular-nums">{money(line.cost)}</span>
                                    <Link
                                        href="/vaste-activa"
                                        className={buttonVariants({
                                            variant: 'link',
                                            size: 'sm',
                                            className: 'h-auto px-0',
                                        })}
                                    >
                                        {t.vasteActiva.count(line.assets)}
                                    </Link>
                                    {canAddDocument && (
                                        <MakeAssetDialog
                                            opening
                                            line={line}
                                            kostenplaatsen={kostenplaatsen}
                                            life={assetLife}
                                            trigger={
                                                <Button
                                                    variant="outline"
                                                    size="sm"
                                                    aria-label={t.vasteActiva.makeOf(line.account)}
                                                >
                                                    <PackagePlusIcon data-icon="inline-start" />
                                                    {t.vasteActiva.make}
                                                </Button>
                                            }
                                        />
                                    )}
                                </li>
                            ))}
                        </ul>
                    </CardContent>
                </Card>
            )}
            {entry &&
                xaf?.files.map((file) => (
                    <a
                        key={file.kind}
                        href={`/beginbalans/xaf?kind=${file.kind}`}
                        download
                        className="inline-flex items-center gap-2 self-start text-sm underline underline-offset-4"
                    >
                        <FileDownIcon aria-hidden className="size-4" />
                        {b.xaf.history(file.fiscalYear)}
                    </a>
                ))}
            {entry && (
                <Card className="max-w-4xl">
                    <CardHeader className="flex flex-row items-center justify-between gap-2">
                        <CardTitle>{t.boeking.document}</CardTitle>
                        {canAddDocument && <AddDocument entry={entry.id} />}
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
            )}
        </Page>
    );
}
