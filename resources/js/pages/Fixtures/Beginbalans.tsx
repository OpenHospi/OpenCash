// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link } from '@inertiajs/react';
import { CircleAlertIcon, CircleCheckIcon, PackagePlusIcon, UploadIcon } from 'lucide-react';

import { type AccountKind, AccountLink, KindBadge } from '@/components/account-link';
import { AmountInput } from '@/components/AmountInput';
import { type AssetLine, MakeAssetDialog } from '@/components/make-asset-dialog';
import type { Numbered } from '@/components/numbered-select';
import { Page } from '@/components/page';
import { Button, buttonVariants } from '@/components/ui/button';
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
    canBook,
    kostenplaatsen,
    assetLines,
    boekjaar,
    rows,
    total,
}: {
    canBook: boolean;
    kostenplaatsen: Numbered[];
    /** Start balances on an asset account and how many fixed assets were made from each. */
    assetLines: (AssetLine & { account: string; assets: number })[];
    boekjaar: string;
    rows: Row[];
    total: { debit: number; credit: number };
}) {
    const t = useMessages();
    const b = t.beginbalans;
    const { money } = useFormat();
    const v = t.vasteActiva;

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
                                <TableRow key={row.number}>
                                    <TableHead scope="row" className="font-normal whitespace-normal">
                                        <AccountLink number={row.number} name={row.name} />
                                        {assetLines
                                            .filter((line) => line.account === row.number)
                                            .map((line) => (
                                                <div
                                                    key={line.account}
                                                    className="mt-1 flex flex-wrap items-center gap-2"
                                                >
                                                    <Link
                                                        href="/_fixtures/vaste-activa"
                                                        className={buttonVariants({
                                                            variant: 'link',
                                                            size: 'sm',
                                                            className: 'h-auto px-0',
                                                        })}
                                                    >
                                                        {v.count(line.assets)}
                                                    </Link>
                                                    {canBook && (
                                                        <MakeAssetDialog
                                                            opening
                                                            line={line}
                                                            kostenplaatsen={kostenplaatsen}
                                                            trigger={
                                                                <Button
                                                                    type="button"
                                                                    variant="outline"
                                                                    size="sm"
                                                                    aria-label={v.makeOf(`${row.number} ${row.name}`)}
                                                                >
                                                                    <PackagePlusIcon data-icon="inline-start" />
                                                                    {v.make}
                                                                </Button>
                                                            }
                                                        />
                                                    )}
                                                </div>
                                            ))}
                                    </TableHead>
                                    <TableCell className="hidden md:table-cell">
                                        <KindBadge kind={row.kind} />
                                    </TableCell>
                                    <TableCell>
                                        <AmountInput
                                            name={`saldo[${row.number}]`}
                                            label={`${b.start} ${row.number} ${row.name}`}
                                            labelClassName="sr-only"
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
