// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { PlusIcon } from 'lucide-react';

import { AmountInput } from '@/components/AmountInput';
import { DatePicker } from '@/components/DatePicker';
import { FormDialog } from '@/components/form-dialog';
import { Page } from '@/components/page';
import { Button } from '@/components/ui/button';
import { Field, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useFormat, useMessages } from '@/lang';

interface Asset {
    name: string;
    purchased: string;
    cost: number;
    years: number;
    depreciated: number;
    bookValue: number;
    account: string;
    kostenplaats: string;
}

/** Lists the fixed assets with the depreciation and book value the server computed. */
export default function VasteActiva({
    canBook,
    threshold,
    assets,
}: {
    canBook: boolean;
    threshold: number;
    assets: Asset[];
}) {
    const t = useMessages();
    const v = t.vasteActiva;
    const { date, money } = useFormat();

    return (
        <Page
            title={t.navigation.vasteActiva}
            crumbs={[{ label: t.navigation.boekingen, href: '/_fixtures/boekingen' }]}
            line={v.threshold(money(threshold))}
            action={
                canBook && (
                    <FormDialog
                        trigger={
                            <Button>
                                <PlusIcon data-icon="inline-start" />
                                {v.add}
                            </Button>
                        }
                        title={v.add}
                        submit={t.common.save}
                    >
                        <Field>
                            <FieldLabel htmlFor="asset-name">{t.common.name}</FieldLabel>
                            <Input id="asset-name" required />
                        </Field>
                        <DatePicker name="purchased" label={v.purchased} />
                        <AmountInput name="cost" label={v.cost} />
                        <Field>
                            <FieldLabel htmlFor="asset-years">{v.years}</FieldLabel>
                            <Input
                                id="asset-years"
                                type="number"
                                min={1}
                                max={50}
                                inputMode="numeric"
                                className="max-w-24"
                                required
                            />
                        </Field>
                    </FormDialog>
                )
            }
        >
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
                        </TableRow>
                    </TableHeader>
                    <TableBody>
                        {assets.map((asset) => (
                            <TableRow key={asset.name}>
                                <TableHead scope="row" className="font-normal whitespace-normal">
                                    {asset.name}
                                    <div className="text-xs text-muted-foreground">
                                        {asset.account} · {asset.kostenplaats}
                                    </div>
                                </TableHead>
                                <TableCell className="hidden tabular-nums sm:table-cell">
                                    {date(asset.purchased)}
                                </TableCell>
                                <TableCell className="text-right tabular-nums">{money(asset.cost)}</TableCell>
                                <TableCell className="hidden md:table-cell">{v.yearsValue(asset.years)}</TableCell>
                                <TableCell className="hidden text-right tabular-nums md:table-cell">
                                    {money(asset.depreciated)}
                                </TableCell>
                                <TableCell className="text-right tabular-nums">{money(asset.bookValue)}</TableCell>
                            </TableRow>
                        ))}
                    </TableBody>
                </Table>
            </div>
        </Page>
    );
}
