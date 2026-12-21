// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, router, usePage } from '@inertiajs/react';
import { DownloadIcon, InfoIcon } from 'lucide-react';
import { useEffect, useState } from 'react';

import { BankLogo } from '@/components/bank-logo';
import { Page } from '@/components/page';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Button, buttonVariants } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Empty, EmptyHeader, EmptyTitle } from '@/components/ui/empty';
import { Field, FieldLabel } from '@/components/ui/field';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip';
import { useFormat, useMessages, validationMessage } from '@/lang';

interface Declaratie {
    id: number;
    href: string;
    date: string;
    person: string;
    description: string;
    cents: number;
    /** The IBAN in groups of four. */
    iban: string | null;
    /** The payment file that holds it, until it is released. */
    file: { id: number; href: string } | null;
}

interface Bank {
    value: string;
    name: string;
    /** The bank code of a Dutch IBAN, for the bank's logo. */
    bankCode: string | null;
    iban: string;
    /** Whether OpenCash writes a payment file for the bank of this account. */
    file: boolean;
}

interface Props {
    banks: Bank[];
    declaraties: Declaratie[];
    /** The penningmeester pays; every other role only reads. */
    canPay: boolean;
}

type Method = 'file' | 'hand';

const PAYMENT_FILES = '/declaraties/betaalbestanden';

/**
 * The approved declaraties that wait for payment, and the SEPA payment file the penningmeester makes of them
 * for an account whose bank OpenCash writes one for.
 */
export default function Uitbetalen({ banks, declaraties, canPay }: Props) {
    const t = useMessages();
    const d = t.declaraties;
    const format = useFormat();
    const page = usePage();
    const { errors } = page.props;
    const download = page.flash.download;
    const [bank, setBank] = useState(banks[0]?.value ?? '');
    const [chosen, setChosen] = useState<number[]>([]);
    const [picked, setPicked] = useState<Method | null>(null);
    const account = banks.find(({ value }) => value === bank);
    const method: Method = account?.file ? (picked ?? 'file') : 'hand';
    const filing = canPay && method === 'file';
    const inFiles = declaraties.some((declaratie) => declaratie.file);
    const open = declaraties.filter((declaratie) => !declaratie.file);
    const total = declaraties
        .filter((declaratie) => chosen.includes(declaratie.id))
        .reduce((sum, declaratie) => sum + declaratie.cents, 0);
    const error = errors.declaraties ?? errors.bank;

    useEffect(() => {
        if (typeof download === 'string') window.location.assign(download);
    }, [download]);

    const toggle = (id: number, on: boolean) =>
        setChosen((current) => (on ? [...current, id] : current.filter((other) => other !== id)));
    const makeFile = () =>
        router.post(
            PAYMENT_FILES,
            { bank: Number(bank), declaraties: chosen },
            { preserveScroll: true, onSuccess: () => setChosen([]) },
        );

    return (
        <Page
            title={t.navigation.uitbetalen}
            crumbs={[{ label: t.navigation.declaraties, href: '/declaraties' }]}
            action={
                filing && (
                    <>
                        <Tooltip>
                            <TooltipTrigger
                                render={<Button type="button" variant="ghost" size="icon-sm" aria-label={d.fileHint} />}
                            >
                                <InfoIcon />
                            </TooltipTrigger>
                            <TooltipContent className="max-w-64">{d.fileHint}</TooltipContent>
                        </Tooltip>
                        <Button onClick={makeFile} disabled={chosen.length === 0}>
                            <DownloadIcon data-icon="inline-start" />
                            {d.makeFile}
                        </Button>
                    </>
                )
            }
            line={chosen.length > 0 ? d.chosen(chosen.length, format.money(total)) : undefined}
            filters={
                canPay &&
                banks.length > 0 && (
                    <>
                        <Field orientation="horizontal" className="w-full min-w-0 sm:w-auto">
                            <FieldLabel htmlFor="bank" className="flex-none">
                                {d.payFrom}
                            </FieldLabel>
                            <Select
                                items={banks.map(({ value, name, iban }) => ({ value, label: `${name} · ${iban}` }))}
                                value={bank}
                                onValueChange={(value: string | null) => {
                                    if (!value) return;
                                    setBank(value);
                                    setPicked(null);
                                }}
                            >
                                <SelectTrigger id="bank" className="min-w-0 flex-1 sm:flex-none">
                                    <SelectValue className="truncate" />
                                </SelectTrigger>
                                <SelectContent>
                                    {banks.map((item) => (
                                        <SelectItem key={item.value} value={item.value}>
                                            <BankLogo code={item.bankCode} />
                                            {item.name} · <span className="tabular-nums">{item.iban}</span>
                                        </SelectItem>
                                    ))}
                                </SelectContent>
                            </Select>
                        </Field>
                        {account?.file && (
                            <ToggleGroup
                                variant="outline"
                                aria-label={d.method}
                                value={[method]}
                                onValueChange={(value: string[]) => {
                                    const next = value[0];
                                    if (next === 'file' || next === 'hand') setPicked(next);
                                }}
                            >
                                <ToggleGroupItem value="file">{d.methodFile}</ToggleGroupItem>
                                <ToggleGroupItem value="hand">{d.methodHand}</ToggleGroupItem>
                            </ToggleGroup>
                        )}
                    </>
                )
            }
        >
            {canPay && account && !account.file && (
                <Alert>
                    <InfoIcon />
                    <AlertDescription>{d.noFile}</AlertDescription>
                </Alert>
            )}
            {canPay && banks.length === 0 && (
                <Alert variant="attention">
                    <InfoIcon />
                    <AlertDescription>
                        <Link href="/settings/bankrekeningen" className="underline underline-offset-4">
                            {d.noBank}
                        </Link>
                    </AlertDescription>
                </Alert>
            )}
            {error && (
                <Alert variant="destructive">
                    <AlertDescription>{validationMessage(t, error)}</AlertDescription>
                </Alert>
            )}
            {declaraties.length === 0 ? (
                <Empty className="border">
                    <EmptyHeader>
                        <EmptyTitle>{d.nothingToPay}</EmptyTitle>
                    </EmptyHeader>
                </Empty>
            ) : (
                <div className="overflow-x-auto rounded-lg border">
                    <Table>
                        <TableCaption className="sr-only">{d.payCaption}</TableCaption>
                        <TableHeader className="bg-muted">
                            <TableRow>
                                {filing && (
                                    <TableHead scope="col" className="w-10">
                                        <Checkbox
                                            aria-label={d.chooseAll}
                                            checked={open.length > 0 && chosen.length === open.length}
                                            indeterminate={chosen.length > 0 && chosen.length < open.length}
                                            disabled={open.length === 0}
                                            onCheckedChange={(checked) =>
                                                setChosen(checked === true ? open.map(({ id }) => id) : [])
                                            }
                                        />
                                    </TableHead>
                                )}
                                <TableHead scope="col" className="hidden sm:table-cell">
                                    {t.common.date}
                                </TableHead>
                                <TableHead scope="col">{t.common.description}</TableHead>
                                <TableHead scope="col" className="hidden lg:table-cell">
                                    {d.iban}
                                </TableHead>
                                <TableHead scope="col" className="text-right">
                                    {t.common.amount}
                                </TableHead>
                                {inFiles && (
                                    <TableHead scope="col">
                                        <span className="sr-only">{d.inFile}</span>
                                    </TableHead>
                                )}
                            </TableRow>
                        </TableHeader>
                        <TableBody>
                            {declaraties.map((declaratie) => (
                                <TableRow key={declaratie.id}>
                                    {filing && (
                                        <TableCell>
                                            {!declaratie.file && (
                                                <Checkbox
                                                    aria-label={d.choose(declaratie.description)}
                                                    checked={chosen.includes(declaratie.id)}
                                                    onCheckedChange={(checked) =>
                                                        toggle(declaratie.id, checked === true)
                                                    }
                                                />
                                            )}
                                        </TableCell>
                                    )}
                                    <TableCell className="hidden tabular-nums sm:table-cell">
                                        {format.date(declaratie.date)}
                                    </TableCell>
                                    <TableCell className="whitespace-normal">
                                        <Link
                                            href={declaratie.href}
                                            className="underline-offset-4 hover:underline"
                                            aria-label={d.open(declaratie.description)}
                                        >
                                            {declaratie.description}
                                        </Link>
                                        <div className="text-muted-foreground">
                                            <span className="tabular-nums sm:hidden">
                                                {format.date(declaratie.date)} ·{' '}
                                            </span>
                                            {declaratie.person}
                                        </div>
                                        {declaratie.iban && (
                                            <div className="text-muted-foreground tabular-nums lg:hidden">
                                                {declaratie.iban}
                                            </div>
                                        )}
                                    </TableCell>
                                    <TableCell className="hidden tabular-nums lg:table-cell">
                                        {declaratie.iban ?? '–'}
                                    </TableCell>
                                    <TableCell className="text-right tabular-nums">
                                        {format.money(declaratie.cents)}
                                    </TableCell>
                                    {inFiles && (
                                        <TableCell>
                                            {declaratie.file && (
                                                <div className="flex flex-col items-end gap-1 sm:flex-row sm:items-center sm:justify-end sm:gap-2">
                                                    <a
                                                        href={declaratie.file.href}
                                                        className={buttonVariants({ size: 'sm', variant: 'outline' })}
                                                    >
                                                        <DownloadIcon data-icon="inline-start" />
                                                        <span className="sr-only sm:not-sr-only">
                                                            {d.downloadAgain}
                                                        </span>
                                                    </a>
                                                    {canPay && (
                                                        <Button
                                                            size="sm"
                                                            variant="ghost"
                                                            aria-label={d.releaseOf(declaratie.description)}
                                                            onClick={() =>
                                                                router.post(
                                                                    `/declaraties/${declaratie.id}/vrijgave`,
                                                                    {},
                                                                    { preserveScroll: true },
                                                                )
                                                            }
                                                        >
                                                            {d.release}
                                                        </Button>
                                                    )}
                                                </div>
                                            )}
                                        </TableCell>
                                    )}
                                </TableRow>
                            ))}
                        </TableBody>
                    </Table>
                </div>
            )}
        </Page>
    );
}
