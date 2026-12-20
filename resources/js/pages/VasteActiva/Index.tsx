// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, router } from '@inertiajs/react';
import {
    ArchiveXIcon,
    CircleAlertIcon,
    CircleCheckIcon,
    CircleDashedIcon,
    PackagePlusIcon,
    ReceiptTextIcon,
    SettingsIcon,
    Trash2Icon,
} from 'lucide-react';
import { useRef, useState } from 'react';

import { AmountInput } from '@/components/AmountInput';
import { DatePicker } from '@/components/DatePicker';
import { FormDialog } from '@/components/form-dialog';
import { Hint } from '@/components/hint';
import { fieldsOf, MakeAssetDialog } from '@/components/make-asset-dialog';
import type { Numbered } from '@/components/numbered-select';
import { Page } from '@/components/page';
import { type RowDialog, RowActions, rowActionsCell } from '@/components/row-actions';
import { Badge } from '@/components/ui/badge';
import { Button, buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox } from '@/components/ui/checkbox';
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
import { useFormat, useMessages, validationMessage } from '@/lang';
import { cn } from 'cn';

type Kind = 'onroerende_zaak' | 'roerende_zaak' | 'investeringsdienst';

interface Asset {
    id: number;
    name: string;
    kind: Kind;
    purchased: string;
    cost: number;
    years: number;
    residual: number;
    depreciated: number;
    bookValue: number;
    kostenplaats: string | null;
    account: string;
    entry: number;
    /** The ledger pages of the cumulatieve afschrijvingen and of the cost account, in the shown boekjaar. */
    ledger: { depreciated: Ledger | null; bookValue: Ledger };
}

interface Ledger {
    href: string;
    number: string;
}

/** The register against the balans, per RGS group of asset accounts. */
interface Group {
    group: string;
    accounts: string[];
    register: number;
    ledger: number;
    matches: boolean;
    /** The balans minus the register. */
    difference: number;
    /** Whether the lines still without an asset are the whole difference. */
    explained: boolean;
}

interface Pending {
    line: number;
    /** Whether the vereniging was btw-plichtig on the line's date. */
    plichtig: boolean;
    /** The voorbelasting of the entry when the line is its only purchase. */
    btw: number | null;
    entry: number;
    number: string;
    date: string;
    description: string;
    /** The account the line is on, as "0100 Inventaris". */
    account: string;
    cents: number;
    /** A line of the beginbalans, which holds the book value of older purchases. */
    opening: boolean;
}

interface Depreciation {
    boekjaar: number;
    label: string;
    date: string;
    open: boolean;
    lines: { asset: string; kostenplaats: string | null; cents: number }[];
    total: number;
    booked: { id: number; number: string } | null;
}

/** The book value and the gain (positive) or loss the server computed for a disposal. */
interface Disposal {
    id: number;
    bookValue: number;
    proceeds: number;
    cents: number;
}

interface Props {
    canBook: boolean;
    canConfigure: boolean;
    settings: { activeringsgrens: number | null; afschrijvingstermijn: number | null };
    assets: Asset[];
    groups: Group[];
    pending: Pending[];
    depreciation: Depreciation;
    accounts: { value: string; label: string }[];
    disposal: Disposal | null;
    /** The active kostenplaatsen, for an asset made of a line. */
    kostenplaatsen: Numbered[];
    errors: Record<string, string>;
}

const REGISTER = '/vaste-activa';

/** Shows the register of fixed assets with the depreciation and book value the server computed, against the balans. */
export default function VasteActivaIndex({
    canBook,
    canConfigure,
    settings,
    assets,
    groups,
    pending,
    depreciation,
    accounts,
    disposal,
    kostenplaatsen,
    errors,
}: Props) {
    const t = useMessages();
    const v = t.vasteActiva;
    const { date, money } = useFormat();
    const error = (field: string) => errors[field] && validationMessage(t, errors[field]);
    const total = (pick: (asset: Asset) => number) => assets.reduce((sum, asset) => sum + pick(asset), 0);
    const [setting, setSetting] = useState(false);
    const grens = settings.activeringsgrens;

    return (
        <Page
            title={t.navigation.vasteActiva}
            line={
                grens === null ? (
                    <>
                        {v.noThreshold}
                        {canConfigure && (
                            <>
                                {' · '}
                                <Button
                                    variant="link"
                                    className="h-auto p-0 align-baseline"
                                    onClick={() => setSetting(true)}
                                >
                                    {v.setThreshold}
                                </Button>
                            </>
                        )}
                    </>
                ) : (
                    v.threshold(money(grens))
                )
            }
            action={
                canConfigure && (
                    <Settings settings={settings} errors={errors} open={setting} onOpenChange={setSetting} />
                )
            }
        >
            {error('asset') && (
                <p role="alert" className="text-sm text-destructive">
                    {error('asset')}
                </p>
            )}
            {pending.length > 0 && (
                <Card>
                    <CardHeader>
                        <CardTitle>
                            <h2 className="flex items-center gap-2">
                                <CircleAlertIcon className="size-4 text-muted-foreground" aria-hidden />
                                {v.pending}
                                <Badge variant="secondary" className="tabular-nums">
                                    {pending.length}
                                </Badge>
                                <Hint text={v.pendingLine} />
                            </h2>
                        </CardTitle>
                    </CardHeader>
                    <CardContent>
                        <ul className="divide-y">
                            {pending.map((line) => {
                                const below = grens !== null && !line.opening && line.cents < grens;
                                return (
                                    <li
                                        key={line.line}
                                        className="grid gap-2 py-3 first:pt-0 last:pb-0 sm:grid-cols-[minmax(0,1fr)_8rem_17rem] sm:items-center sm:gap-4"
                                    >
                                        <div className="min-w-0">
                                            <Link
                                                href={`/boekingen/${line.entry}`}
                                                className="font-medium break-words underline-offset-4 hover:underline"
                                            >
                                                {line.description}
                                            </Link>
                                            <div className="text-sm text-muted-foreground tabular-nums">
                                                {line.number} · {date(line.date)} · {line.account}
                                            </div>
                                        </div>
                                        <div className="tabular-nums sm:text-right">{money(line.cents)}</div>
                                        <div className="flex flex-wrap items-center gap-2 sm:justify-end">
                                            {below && <Badge variant="outline">{v.belowThresholdShort}</Badge>}
                                            {canBook &&
                                                (below ? (
                                                    <Link
                                                        href={`/boekingen/${line.entry}/correctie`}
                                                        className={cn(
                                                            buttonVariants({ variant: 'outline', size: 'sm' }),
                                                            'border-input',
                                                        )}
                                                    >
                                                        <ReceiptTextIcon data-icon="inline-start" />
                                                        {v.toCosts}
                                                    </Link>
                                                ) : (
                                                    <MakeAssetDialog
                                                        line={{
                                                            line: line.line,
                                                            date: line.date,
                                                            cost: line.cents,
                                                            name: line.description,
                                                            plichtig: line.plichtig,
                                                            btw: line.btw,
                                                        }}
                                                        opening={line.opening}
                                                        kostenplaatsen={kostenplaatsen}
                                                        life={settings.afschrijvingstermijn}
                                                        trigger={
                                                            <Button size="sm" aria-label={v.makeOf(line.description)}>
                                                                <PackagePlusIcon data-icon="inline-start" />
                                                                {v.make}
                                                            </Button>
                                                        }
                                                    />
                                                ))}
                                        </div>
                                    </li>
                                );
                            })}
                        </ul>
                    </CardContent>
                </Card>
            )}
            {assets.length === 0 ? (
                <p className="text-sm text-muted-foreground">{v.empty}</p>
            ) : (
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
                                        <Link
                                            href={`/boekingen/${asset.entry}`}
                                            className="underline-offset-4 hover:underline"
                                        >
                                            {asset.name}
                                        </Link>
                                        <div className="text-xs text-muted-foreground">
                                            {v.kinds[asset.kind]}
                                            {asset.kostenplaats && ` · ${asset.kostenplaats}`}
                                        </div>
                                    </TableHead>
                                    <TableCell className="hidden tabular-nums sm:table-cell">
                                        {date(asset.purchased)}
                                    </TableCell>
                                    <TableCell className="text-right tabular-nums">{money(asset.cost)}</TableCell>
                                    <TableCell className="hidden md:table-cell">{v.yearsValue(asset.years)}</TableCell>
                                    <TableCell className="hidden text-right tabular-nums md:table-cell">
                                        <LedgerAmount ledger={asset.ledger.depreciated} cents={asset.depreciated} />
                                    </TableCell>
                                    <TableCell className="text-right tabular-nums">
                                        <LedgerAmount ledger={asset.ledger.bookValue} cents={asset.bookValue} />
                                    </TableCell>
                                    {canBook && (
                                        <TableCell className={cn(rowActionsCell, 'text-right')}>
                                            <RowActions
                                                name={asset.name}
                                                actions={[
                                                    {
                                                        label: v.dispose,
                                                        icon: ArchiveXIcon,
                                                        dialog: (dialog) => (
                                                            <Dispose
                                                                asset={asset}
                                                                accounts={accounts}
                                                                disposal={disposal?.id === asset.id ? disposal : null}
                                                                errors={errors}
                                                                dialog={dialog}
                                                            />
                                                        ),
                                                    },
                                                    {
                                                        label: v.remove,
                                                        icon: Trash2Icon,
                                                        destructive: true,
                                                        hint: v.removeLine,
                                                        onSelect: () =>
                                                            router.delete(`${REGISTER}/${asset.id}`, {
                                                                preserveScroll: true,
                                                            }),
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
                                <TableCell className="text-right tabular-nums">
                                    {money(total((asset) => asset.cost))}
                                </TableCell>
                                <TableCell className="hidden md:table-cell" />
                                <TableCell className="hidden text-right tabular-nums md:table-cell">
                                    {money(total((asset) => asset.depreciated))}
                                </TableCell>
                                <TableCell className="text-right tabular-nums">
                                    {money(total((asset) => asset.bookValue))}
                                </TableCell>
                                {canBook && <TableCell />}
                            </TableRow>
                        </TableFooter>
                    </Table>
                </div>
            )}
            {groups.length > 0 && (
                <ul className="grid gap-2 text-sm">
                    {groups.map((group) => (
                        <li key={group.group} className="flex flex-wrap items-center gap-x-2 gap-y-1">
                            {group.matches ? (
                                <CircleCheckIcon className="size-4 text-primary" aria-hidden />
                            ) : group.explained ? (
                                <CircleDashedIcon className="size-4 text-muted-foreground" aria-hidden />
                            ) : (
                                <CircleAlertIcon className="size-4 text-destructive" aria-hidden />
                            )}
                            <span>{v.ledger(group.accounts.join(', '))}</span>
                            <span className="tabular-nums">{money(group.ledger)}</span>
                            <span className="text-muted-foreground">
                                · {v.register} <span className="tabular-nums">{money(group.register)}</span> ·{' '}
                                {group.matches
                                    ? v.matches
                                    : group.explained
                                      ? v.differencePending(money(group.difference))
                                      : v.differs}
                            </span>
                        </li>
                    ))}
                </ul>
            )}
            <DepreciationCard depreciation={depreciation} canConfigure={canConfigure} error={error('boekjaar')} />
        </Page>
    );
}

/** The year's depreciation the server proposes, booked as one entry when the penningmeester confirms. */
function DepreciationCard({
    depreciation,
    canConfigure,
    error,
}: {
    depreciation: Depreciation;
    canConfigure: boolean;
    error: string | undefined;
}) {
    const t = useMessages();
    const v = t.vasteActiva;
    const { date, money } = useFormat();

    return (
        <Card>
            <CardHeader>
                <CardTitle>
                    <h2>{v.depreciation(depreciation.label)}</h2>
                </CardTitle>
                <CardDescription>
                    {depreciation.booked ? (
                        <Link href={`/boekingen/${depreciation.booked.id}`} className="underline underline-offset-4">
                            {v.booked(depreciation.booked.number)}
                        </Link>
                    ) : depreciation.lines.length === 0 ? (
                        v.depreciationNone
                    ) : (
                        v.depreciationLine(date(depreciation.date))
                    )}
                </CardDescription>
            </CardHeader>
            {depreciation.lines.length > 0 && (
                <CardContent>
                    <Table>
                        <TableCaption className="sr-only">{v.depreciation(depreciation.label)}</TableCaption>
                        <TableHeader>
                            <TableRow>
                                <TableHead scope="col">{v.asset}</TableHead>
                                <TableHead scope="col" className="hidden sm:table-cell">
                                    {v.kostenplaats}
                                </TableHead>
                                <TableHead scope="col" className="text-right">
                                    {v.amount}
                                </TableHead>
                            </TableRow>
                        </TableHeader>
                        <TableBody>
                            {depreciation.lines.map((line, index) => (
                                <TableRow key={index}>
                                    <TableHead scope="row" className="font-normal whitespace-normal">
                                        {line.asset}
                                    </TableHead>
                                    <TableCell className="hidden sm:table-cell">{line.kostenplaats}</TableCell>
                                    <TableCell className="text-right tabular-nums">{money(line.cents)}</TableCell>
                                </TableRow>
                            ))}
                        </TableBody>
                        <TableFooter>
                            <TableRow>
                                <TableHead scope="row">{t.common.total}</TableHead>
                                <TableCell className="hidden sm:table-cell" />
                                <TableCell className="text-right tabular-nums">{money(depreciation.total)}</TableCell>
                            </TableRow>
                        </TableFooter>
                    </Table>
                </CardContent>
            )}
            {canConfigure && depreciation.open && depreciation.lines.length > 0 && (
                <CardFooter className="flex-col items-start gap-2">
                    <Button
                        onClick={() =>
                            router.post(
                                `${REGISTER}/afschrijving`,
                                { boekjaar: depreciation.boekjaar },
                                { preserveScroll: true },
                            )
                        }
                    >
                        {v.depreciationSubmit}
                    </Button>
                    {error && (
                        <p role="alert" className="text-sm text-destructive">
                            {error}
                        </p>
                    )}
                </CardFooter>
            )}
        </Card>
    );
}

/** Disposes of or sells one asset; the server computes the gain or loss against the book value. */
function Dispose({
    asset,
    accounts,
    disposal,
    errors,
    dialog,
}: {
    asset: Asset;
    accounts: { value: string; label: string }[];
    disposal: Disposal | null;
    errors: Record<string, string>;
    dialog: RowDialog;
}) {
    const t = useMessages();
    const v = t.vasteActiva;
    const { money } = useFormat();
    const error = (field: string) => errors[field] && validationMessage(t, errors[field]);
    const fields = useRef<HTMLDivElement>(null);
    const [proceeds, setProceeds] = useState<number | null>(0);

    return (
        <FormDialog
            {...dialog}
            title={v.disposeOf(asset.name)}
            line={`${v.bookValue} ${money(asset.bookValue)}`}
            submit={v.disposeSubmit}
            onSubmit={() =>
                router.post(`${REGISTER}/${asset.id}/afvoering`, fieldsOf(fields), {
                    preserveScroll: true,
                    preserveState: true,
                    onSuccess: () => dialog.onOpenChange(false),
                })
            }
        >
            <div ref={fields} className="contents">
                <DatePicker name="date" label={v.disposeDate} error={error('date')} />
                <AmountInput
                    name="proceeds"
                    label={v.proceeds}
                    defaultCents={0}
                    onCents={setProceeds}
                    error={error('proceeds')}
                    required
                />
                <Field data-invalid={errors.account ? true : undefined}>
                    <FieldLabel htmlFor="dispose-account">{v.receivedOn}</FieldLabel>
                    <Select name="account" items={accounts}>
                        <SelectTrigger id="dispose-account" aria-invalid={errors.account ? true : undefined}>
                            <SelectValue />
                        </SelectTrigger>
                        <SelectContent>
                            {accounts.map((account) => (
                                <SelectItem key={account.value} value={account.value}>
                                    {account.label}
                                </SelectItem>
                            ))}
                        </SelectContent>
                    </Select>
                    <FieldError>{error('account')}</FieldError>
                </Field>
                <Field orientation="horizontal">
                    <Checkbox id="dispose-taxed" name="sale_taxed" value="true" />
                    <FieldLabel htmlFor="dispose-taxed">{v.saleTaxed}</FieldLabel>
                </Field>
                <Button
                    type="button"
                    variant="outline"
                    className="self-start"
                    disabled={proceeds === null}
                    onClick={() => {
                        const { date } = fieldsOf(fields);
                        if (date) {
                            router.reload({
                                data: { afvoeren: asset.id, datum: date, opbrengst: proceeds ?? 0 },
                                only: ['disposal'],
                            });
                        }
                    }}
                >
                    {v.calculate}
                </Button>
                <p role="status" className="text-sm">
                    {disposal &&
                        (disposal.cents === 0
                            ? v.noDifference
                            : `${disposal.cents > 0 ? v.gain : v.loss} ${money(Math.abs(disposal.cents))}`)}
                </p>
            </div>
        </FormDialog>
    );
}

/** The penningmeester's activeringsgrens and default useful life. */
function Settings({
    settings,
    errors,
    open,
    onOpenChange: setOpen,
}: {
    settings: Props['settings'];
    errors: Record<string, string>;
    open: boolean;
    onOpenChange: (open: boolean) => void;
}) {
    const t = useMessages();
    const v = t.vasteActiva;
    const error = (field: string) => errors[field] && validationMessage(t, errors[field]);
    const fields = useRef<HTMLDivElement>(null);

    return (
        <FormDialog
            trigger={
                <Button variant="outline">
                    <SettingsIcon aria-hidden />
                    {v.settings}
                </Button>
            }
            open={open}
            onOpenChange={setOpen}
            title={v.settings}
            submit={t.common.save}
            onSubmit={() => {
                const data = fieldsOf(fields);
                router.put(
                    '/settings/vaste-activa',
                    {
                        activeringsgrens: data.activeringsgrens ?? null,
                        afschrijvingstermijn: data.afschrijvingstermijn ?? null,
                    },
                    { preserveScroll: true, preserveState: true, onSuccess: () => setOpen(false) },
                );
            }}
        >
            <div ref={fields} className="contents">
                <AmountInput
                    name="activeringsgrens"
                    label={v.threshold0}
                    defaultCents={settings.activeringsgrens ?? undefined}
                    error={error('activeringsgrens')}
                />
                <Field data-invalid={errors.afschrijvingstermijn ? true : undefined}>
                    <FieldLabel htmlFor="asset-default-life">{v.defaultLife}</FieldLabel>
                    <Input
                        id="asset-default-life"
                        name="afschrijvingstermijn"
                        type="number"
                        min={1}
                        max={50}
                        inputMode="numeric"
                        className="max-w-24"
                        defaultValue={settings.afschrijvingstermijn ?? undefined}
                    />
                    <FieldError>{error('afschrijvingstermijn')}</FieldError>
                </Field>
            </div>
        </FormDialog>
    );
}

/** An amount that opens the ledger page of the account it comes from, where the chart has that account. */
function LedgerAmount({ ledger, cents }: { ledger: Ledger | null; cents: number }) {
    const t = useMessages();
    const { money } = useFormat();
    if (ledger === null) {
        return <>{money(cents)}</>;
    }
    return (
        <Link
            href={ledger.href}
            className="underline-offset-4 hover:underline"
            aria-label={`${money(cents)}, ${t.rapporten.openAccount(ledger.number)}`}
        >
            {money(cents)}
        </Link>
    );
}
