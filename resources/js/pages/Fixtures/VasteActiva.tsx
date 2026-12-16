// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { Link, router } from '@inertiajs/react';
import { ArchiveXIcon, CircleAlertIcon, CircleCheckIcon, MinusIcon, PlusIcon } from 'lucide-react';
import { useState } from 'react';

import { AmountInput } from '@/components/AmountInput';
import { DatePicker } from '@/components/DatePicker';
import { FormDialog } from '@/components/form-dialog';
import { type RowDialog, RowActions, rowActionsCell } from '@/components/row-actions';
import { Page } from '@/components/page';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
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
import { cn } from 'cn';
import { useFormat, useMessages } from '@/lang';

interface Asset {
    id: number;
    name: string;
    purchased: string;
    cost: number;
    years: number;
    residual: number;
    depreciated: number;
    bookValue: number;
    kostenplaats: string;
    links: { cost: string; depreciated: string; bookValue: string };
}

interface Total {
    cost: number;
    depreciated: number;
    bookValue: number;
    ledger: number;
    account: string;
    matches: boolean;
}

interface Pending {
    number: string;
    date: string;
    description: string;
    cents: number;
}

/** The gain or loss the server computed for disposing of one asset at the proceeds asked. */
interface Disposal {
    id: number;
    bookValue: number;
    proceeds: number;
    kind: 'gain' | 'loss' | 'none';
    cents: number;
}

/** Shows the register of fixed assets with the depreciation and book value the server computed, totalled against the balance account. */
export default function VasteActiva({
    canBook,
    threshold,
    assets,
    total,
    pending,
    disposal,
}: {
    canBook: boolean;
    threshold: number;
    assets: Asset[];
    total: Total;
    pending: Pending[];
    disposal: Disposal | null;
}) {
    const t = useMessages();
    const v = t.vasteActiva;
    const { date, money } = useFormat();
    const matches = total.matches;
    const amount = (cents: number, href: string) => (
        <Link href={href} className="underline-offset-4 hover:underline">
            {money(cents)}
        </Link>
    );

    return (
        <Page
            title={t.navigation.vasteActiva}
            crumbs={[{ label: t.navigation.boekingen, href: '/_fixtures/boekingen' }]}
            line={v.threshold(money(threshold))}
        >
            {pending.length > 0 && (
                <Alert>
                    <CircleAlertIcon />
                    <AlertTitle>{v.pending}</AlertTitle>
                    <AlertDescription>
                        <p>{v.pendingLine}</p>
                        <ul>
                            {pending.map((line) => (
                                <li key={line.number}>
                                    <Link
                                        href={`/_fixtures/boekingen/${line.number}`}
                                        className="underline underline-offset-4"
                                    >
                                        {line.number} {line.description}
                                    </Link>{' '}
                                    · {date(line.date)} · {money(line.cents)}
                                </li>
                            ))}
                        </ul>
                    </AlertDescription>
                </Alert>
            )}
            <div className="overflow-x-auto rounded-lg border">
                <Table>
                    <TableCaption className="sr-only">{v.caption}</TableCaption>
                    <TableHeader className="bg-muted">
                        <TableRow>
                            <TableHead scope="col">{t.common.name}</TableHead>
                            <TableHead scope="col" className="hidden sm:table-cell">
                                {v.purchased}
                            </TableHead>
                            <TableHead scope="col" className="text-right">
                                {v.cost}
                            </TableHead>
                            <TableHead scope="col" className="hidden md:table-cell">
                                {v.years}
                            </TableHead>
                            <TableHead scope="col" className="hidden text-right md:table-cell">
                                {v.depreciated}
                            </TableHead>
                            <TableHead scope="col" className="text-right">
                                {v.bookValue}
                            </TableHead>
                            {canBook && (
                                <TableHead scope="col">
                                    <span className="sr-only">{v.actions}</span>
                                </TableHead>
                            )}
                        </TableRow>
                    </TableHeader>
                    <TableBody>
                        {assets.map((asset) => (
                            <TableRow key={asset.id}>
                                <TableHead scope="row" className="font-normal whitespace-normal">
                                    {asset.name}
                                    <div className="text-xs text-muted-foreground">{asset.kostenplaats}</div>
                                </TableHead>
                                <TableCell className="hidden tabular-nums sm:table-cell">
                                    {date(asset.purchased)}
                                </TableCell>
                                <TableCell className="text-right tabular-nums">
                                    {amount(asset.cost, asset.links.cost)}
                                </TableCell>
                                <TableCell className="hidden md:table-cell">{v.yearsValue(asset.years)}</TableCell>
                                <TableCell className="hidden text-right tabular-nums md:table-cell">
                                    {amount(asset.depreciated, asset.links.depreciated)}
                                </TableCell>
                                <TableCell className="text-right tabular-nums">
                                    {amount(asset.bookValue, asset.links.bookValue)}
                                </TableCell>
                                {canBook && (
                                    <TableCell className={cn(rowActionsCell, 'text-right')}>
                                        <RowActions
                                            name={asset.name}
                                            actions={[
                                                {
                                                    label: v.dispose,
                                                    icon: ArchiveXIcon,
                                                    destructive: true,
                                                    dialog: (dialog) => (
                                                        <Dispose
                                                            asset={asset}
                                                            disposal={disposal?.id === asset.id ? disposal : null}
                                                            dialog={dialog}
                                                        />
                                                    ),
                                                },
                                            ]}
                                        />
                                    </TableCell>
                                )}
                            </TableRow>
                        ))}
                    </TableBody>
                    <TableFooter>
                        <TableRow>
                            <TableHead scope="row">{t.common.total}</TableHead>
                            <TableCell className="hidden sm:table-cell" />
                            <TableCell className="text-right tabular-nums">{money(total.cost)}</TableCell>
                            <TableCell className="hidden md:table-cell" />
                            <TableCell className="hidden text-right tabular-nums md:table-cell">
                                {money(total.depreciated)}
                            </TableCell>
                            <TableCell className="text-right tabular-nums">{money(total.bookValue)}</TableCell>
                            {canBook && <TableCell />}
                        </TableRow>
                        <TableRow>
                            <TableHead scope="row" className="font-normal">
                                {v.ledger(total.account)}
                                <span className="mt-1 flex items-center gap-1 text-xs">
                                    {matches ? (
                                        <CircleCheckIcon className="size-4 text-primary" />
                                    ) : (
                                        <CircleAlertIcon className="size-4" />
                                    )}
                                    {matches ? v.matches : v.differs}
                                </span>
                            </TableHead>
                            <TableCell className="hidden sm:table-cell" />
                            <TableCell />
                            <TableCell className="hidden md:table-cell" />
                            <TableCell className="hidden md:table-cell" />
                            <TableCell className="text-right tabular-nums">{money(total.ledger)}</TableCell>
                            {canBook && <TableCell />}
                        </TableRow>
                    </TableFooter>
                </Table>
            </div>
        </Page>
    );
}

/** Disposes of or sells one asset; the server computes the gain or loss against the book value. */
function Dispose({ asset, disposal, dialog }: { asset: Asset; disposal: Disposal | null; dialog: RowDialog }) {
    const t = useMessages();
    const v = t.vasteActiva;
    const { money } = useFormat();
    const [proceeds, setProceeds] = useState<number | null>(0);

    return (
        <FormDialog
            {...dialog}
            title={v.disposeOf(asset.name)}
            line={`${v.bookValue} ${money(asset.bookValue)}`}
            submit={v.disposeSubmit}
        >
            <DatePicker name="date" label={v.disposeDate} />
            <AmountInput name="proceeds" label={v.proceeds} defaultCents={0} onCents={setProceeds} required />
            <Button
                type="button"
                variant="outline"
                className="self-start"
                disabled={proceeds === null}
                onClick={() =>
                    router.reload({
                        data: { afvoeren: asset.id, opbrengst: proceeds ?? 0 },
                        only: ['disposal'],
                    })
                }
            >
                {v.calculate}
            </Button>
            <p role="status" className="flex items-center gap-1 text-sm">
                {disposal &&
                    (disposal.kind === 'none' ? (
                        v.noDifference
                    ) : (
                        <>
                            {disposal.kind === 'gain' ? (
                                <PlusIcon className="size-4" aria-hidden />
                            ) : (
                                <MinusIcon className="size-4" aria-hidden />
                            )}
                            {disposal.kind === 'gain' ? v.gain : v.loss} {money(disposal.cents)}
                        </>
                    ))}
            </p>
        </FormDialog>
    );
}
