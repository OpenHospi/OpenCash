// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { Link } from '@inertiajs/react';
import {
    ArrowLeftRightIcon,
    CircleAlertIcon,
    CircleCheckIcon,
    MinusIcon,
    NotebookPenIcon,
    PlusIcon,
    Trash2Icon,
    Undo2Icon,
} from 'lucide-react';
import { type KeyboardEvent, useId, useRef, useState } from 'react';

import { type Account, AccountSearch } from '@/components/AccountSearch';
import { AmountInput } from '@/components/AmountInput';
import { DatePicker } from '@/components/DatePicker';
import { Page } from '@/components/page';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, FieldDescription, FieldGroup, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Item, ItemContent, ItemDescription, ItemMedia, ItemTitle } from '@/components/ui/item';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { Textarea } from '@/components/ui/textarea';
import { cn } from 'cn';
import { useFormat, useMessages, validationMessage } from '@/lang';
import type { Messages } from '@/lang/nl';
import receipt from './bon.svg';

type Kind = keyof Messages['newBooking']['kinds'];

interface MemoriaalLine {
    account: string;
    commissie: string | null;
    debit: number;
    credit: number;
}

interface Props {
    kind: Kind;
    accounts: Account[];
    moneyAccounts: { number: string; name: string }[];
    commissies: string[];
    btw: boolean;
    memoriaal: { date: string; description: string; lines: MemoriaalLine[] };
    correction: {
        corrects: string;
        date: string;
        description: string;
        from: string;
        account: string;
        commissie: string;
        cents: number;
        document: string;
    } | null;
    concept: {
        id: string;
        date?: string;
        description?: string;
        from?: string;
        account?: string;
        commissie?: string;
        cents?: number;
    } | null;
    document: { name: string; date: string; cents: number } | null;
    errors: Partial<Record<string, string>>;
}

const kindIcons = { uit: MinusIcon, in: PlusIcon, overboeking: ArrowLeftRightIcon, memoriaal: NotebookPenIcon };

/** Books money out, money in, a transfer between own accounts, or a memoriaal; a correction is one form with a reason. */
export default function NieuweBoeking(props: Props) {
    const t = useMessages();
    const n = t.newBooking;
    const { kind, correction, document } = props;
    const title = correction ? t.boekingen.correctTitle(correction.corrects) : n.title;

    const form = (
        <form onSubmit={(event) => event.preventDefault()} className="flex flex-col gap-6">
            {correction && (
                <Alert>
                    <Undo2Icon />
                    <AlertTitle>{n.correcting(correction.corrects)}</AlertTitle>
                    <AlertDescription>{t.boekingen.correctLine}</AlertDescription>
                </Alert>
            )}
            {kind === 'memoriaal' ? (
                <Memoriaal {...props} />
            ) : kind === 'overboeking' ? (
                <Overboeking {...props} />
            ) : (
                <Money {...props} />
            )}
            {correction && (
                <Field>
                    <FieldLabel htmlFor="reason">{t.boekingen.reason}</FieldLabel>
                    <Textarea id="reason" name="reason" required aria-describedby="reason-hint" />
                    <FieldDescription id="reason-hint">{n.reasonRequired}</FieldDescription>
                </Field>
            )}
            {kind !== 'memoriaal' && <Actions correcting={Boolean(correction)} />}
        </form>
    );

    return (
        <Page title={title} crumbs={[{ label: t.navigation.boekingen, href: '/_fixtures/boekingen' }]}>
            {!correction && <KindChoice current={kind} />}
            {document ? (
                <div className="grid grid-cols-1 items-start gap-6 lg:grid-cols-2">
                    <Card className="lg:sticky lg:top-4">
                        <CardHeader>
                            <CardTitle className="truncate text-base">{document.name}</CardTitle>
                        </CardHeader>
                        <CardContent>
                            <img
                                src={receipt}
                                alt={t.documenten.preview(document.name)}
                                className="w-full rounded-md border"
                            />
                        </CardContent>
                    </Card>
                    {form}
                </div>
            ) : (
                <div className="max-w-3xl">{form}</div>
            )}
        </Page>
    );
}

function KindChoice({ current }: { current: Kind }) {
    const t = useMessages();
    const n = t.newBooking;
    const kinds = Object.keys(n.kinds) as Kind[];

    return (
        <nav aria-label={n.kindLabel} className="grid grid-cols-2 gap-2 lg:grid-cols-4">
            {kinds.map((kind) => {
                const Icon = kindIcons[kind];
                return (
                    <Item
                        key={kind}
                        variant="outline"
                        size="sm"
                        className={cn('h-full', kind === current && 'border-primary bg-muted')}
                        render={
                            <Link
                                href={`/_fixtures/boekingen/nieuw?soort=${kind}`}
                                aria-current={kind === current ? 'page' : undefined}
                            />
                        }
                    >
                        <ItemMedia variant="icon">
                            <Icon />
                        </ItemMedia>
                        <ItemContent>
                            <ItemTitle>{n.kinds[kind]}</ItemTitle>
                            <ItemDescription className="hidden sm:block">{n.kindLines[kind]}</ItemDescription>
                        </ItemContent>
                    </Item>
                );
            })}
        </nav>
    );
}

function Actions({ correcting, disabled = false }: { correcting: boolean; disabled?: boolean }) {
    const t = useMessages();
    return (
        <div className="flex flex-wrap gap-2">
            <Button type="submit" disabled={disabled}>
                {correcting ? t.boekingen.correctSubmit : t.newBooking.book}
            </Button>
            {!correcting && (
                <Button type="button" variant="outline">
                    {t.boekingen.saveConcept}
                </Button>
            )}
            <Button variant="ghost" nativeButton={false} render={<Link href="/_fixtures/boekingen" />}>
                {t.common.cancel}
            </Button>
        </div>
    );
}

function SimpleSelect({
    id,
    label,
    items,
    defaultValue,
    name,
}: {
    id: string;
    label: string;
    items: { value: string; label: string }[];
    defaultValue?: string;
    name: string;
}) {
    return (
        <Field>
            <FieldLabel htmlFor={id}>{label}</FieldLabel>
            <Select name={name} defaultValue={defaultValue ?? items[0]?.value} items={items}>
                <SelectTrigger id={id} className="w-full">
                    <SelectValue />
                </SelectTrigger>
                <SelectContent>
                    {items.map((item) => (
                        <SelectItem key={item.value} value={item.value}>
                            {item.label}
                        </SelectItem>
                    ))}
                </SelectContent>
            </Select>
        </Field>
    );
}

function Money({ kind, accounts, moneyAccounts, commissies, btw, correction, concept, document, errors }: Props) {
    const t = useMessages();
    const n = t.newBooking;
    const start = correction ?? concept;
    const money = moneyAccounts.map((account) => ({ value: account.number, label: account.name }));
    const categories = accounts.filter((account) => account.kind === (kind === 'in' ? 'baten' : 'lasten'));
    const error = errors.date && validationMessage(t, errors.date);

    return (
        <FieldGroup>
            <div className="grid gap-6 sm:grid-cols-2">
                <SimpleSelect
                    id="from"
                    name="from"
                    label={kind === 'in' ? n.receivedOn : n.paidFrom}
                    items={money}
                    defaultValue={start?.from}
                />
                <DatePicker
                    name="date"
                    label={t.common.date}
                    defaultValue={start?.date ?? document?.date}
                    error={error}
                />
            </div>
            <AccountSearch name="account" label={n.category} accounts={categories} defaultNumber={start?.account} />
            <div className="grid gap-6 sm:grid-cols-2">
                <SimpleSelect
                    id="commissie"
                    name="commissie"
                    label={t.common.commissie}
                    items={commissies.map((name) => ({ value: name, label: name }))}
                    defaultValue={start?.commissie}
                />
                {btw && (
                    <SimpleSelect
                        id="btw"
                        name="btw"
                        label={n.btw}
                        items={(Object.keys(n.btwCodes) as (keyof typeof n.btwCodes)[]).map((code) => ({
                            value: code,
                            label: n.btwCodes[code],
                        }))}
                        defaultValue="hoog"
                    />
                )}
            </div>
            <div className="sm:max-w-56">
                <AmountInput name="cents" label={t.common.amount} defaultCents={start?.cents ?? document?.cents} />
            </div>
            <Field>
                <FieldLabel htmlFor="description">{t.common.description}</FieldLabel>
                <Input id="description" name="description" defaultValue={start?.description} required />
            </Field>
            {!document && (
                <Field>
                    <FieldLabel htmlFor="document">{n.document}</FieldLabel>
                    <Input
                        id="document"
                        name="document"
                        type="file"
                        accept="image/*,application/pdf"
                        capture="environment"
                        aria-describedby="document-hint"
                    />
                    <FieldDescription id="document-hint">
                        {correction ? correction.document : n.documentHint}
                    </FieldDescription>
                </Field>
            )}
        </FieldGroup>
    );
}

function Overboeking({ moneyAccounts }: Props) {
    const t = useMessages();
    const n = t.newBooking;
    const money = moneyAccounts.map((account) => ({ value: account.number, label: account.name }));

    return (
        <FieldGroup>
            <div className="grid gap-6 sm:grid-cols-2">
                <SimpleSelect id="from" name="from" label={n.from} items={money} defaultValue={money[0]?.value} />
                <SimpleSelect id="to" name="to" label={n.to} items={money} defaultValue={money[1]?.value} />
            </div>
            <div className="grid gap-6 sm:grid-cols-2">
                <DatePicker name="date" label={t.common.date} />
                <AmountInput name="cents" label={t.common.amount} />
            </div>
            <Field>
                <FieldLabel htmlFor="description">{t.common.description}</FieldLabel>
                <Input id="description" name="description" required />
            </Field>
        </FieldGroup>
    );
}

interface Row extends MemoriaalLine {
    key: number;
    kind?: Account['kind'];
}

function Memoriaal({ accounts, commissies, memoriaal, concept, errors }: Props) {
    const t = useMessages();
    const n = t.newBooking;
    const { money } = useFormat();
    const kindOf = (number: string) => accounts.find((account) => account.number === number)?.kind;
    const start: MemoriaalLine[] =
        memoriaal.lines.length > 0
            ? memoriaal.lines
            : [
                  { account: '', commissie: null, debit: 0, credit: 0 },
                  { account: '', commissie: null, debit: 0, credit: 0 },
              ];
    const [rows, setRows] = useState<Row[]>(() =>
        start.map((line, key) => ({ ...line, key, kind: kindOf(line.account) })),
    );
    const next = useRef(rows.length);
    const tableId = useId();
    // NOTE: no specification governs this: our own design. The difference only guides the form in
    // whole cents; the server checks the balance again before it posts (docs/ARCHITECTURE.md 4.12).
    const difference = rows.reduce((sum, row) => sum + row.debit - row.credit, 0);
    const balanced = difference === 0 && rows.some((row) => row.debit > 0);
    const error = errors.date && validationMessage(t, errors.date);

    const update = (key: number, change: Partial<Row>) =>
        setRows((current) => current.map((row) => (row.key === key ? { ...row, ...change } : row)));
    const addLine = () => {
        const key = next.current++;
        setRows((current) => [
            ...current,
            {
                key,
                account: '',
                commissie: null,
                debit: difference < 0 ? -difference : 0,
                credit: difference > 0 ? difference : 0,
            },
        ]);
        requestAnimationFrame(() =>
            window.document.getElementById(`${tableId}-account-${key}`)?.querySelector('input')?.focus(),
        );
    };
    const onAmountKey = (event: KeyboardEvent<HTMLElement>) => {
        if (event.key === 'Enter' && event.target instanceof HTMLInputElement && event.target.inputMode === 'decimal') {
            event.preventDefault();
            addLine();
        }
    };

    return (
        <div className="flex flex-col gap-6">
            <FieldGroup>
                <div className="grid gap-6 sm:grid-cols-2">
                    <DatePicker
                        name="date"
                        label={t.common.date}
                        defaultValue={memoriaal.date || undefined}
                        error={error}
                    />
                    <Field>
                        <FieldLabel htmlFor="description">{t.common.description}</FieldLabel>
                        <Input id="description" name="description" defaultValue={memoriaal.description} required />
                    </Field>
                </div>
            </FieldGroup>
            <div className="overflow-x-auto rounded-lg border" onKeyDown={onAmountKey}>
                <Table className="min-w-[40rem]">
                    <TableCaption className="sr-only">{n.lines}</TableCaption>
                    <TableHeader className="bg-muted">
                        <TableRow>
                            <TableHead scope="col">{n.account}</TableHead>
                            <TableHead scope="col" className="w-44">
                                {t.common.commissie}
                            </TableHead>
                            <TableHead scope="col" className="w-32 text-right">
                                {n.debit}
                            </TableHead>
                            <TableHead scope="col" className="w-32 text-right">
                                {n.credit}
                            </TableHead>
                            <TableHead scope="col" className="w-10">
                                <span className="sr-only">{t.common.actions}</span>
                            </TableHead>
                        </TableRow>
                    </TableHeader>
                    <TableBody>
                        {rows.map((row, index) => (
                            <TableRow key={row.key} className="align-top hover:bg-transparent">
                                <TableCell id={`${tableId}-account-${row.key}`} className="min-w-56">
                                    <AccountSearch
                                        name={`lines[${index}][account]`}
                                        label={`${n.line(index + 1)}: ${n.account}`}
                                        accounts={accounts}
                                        defaultNumber={row.account}
                                        hideLabel
                                        onAccount={(account) =>
                                            update(row.key, { account: account?.number ?? '', kind: account?.kind })
                                        }
                                    />
                                </TableCell>
                                <TableCell>
                                    {row.kind === 'baten' || row.kind === 'lasten' ? (
                                        <Select
                                            name={`lines[${index}][commissie]`}
                                            defaultValue={row.commissie ?? commissies[0]}
                                            items={commissies.map((c) => ({ value: c, label: c }))}
                                        >
                                            <SelectTrigger
                                                className="w-full"
                                                aria-label={`${n.line(index + 1)}: ${t.common.commissie}`}
                                            >
                                                <SelectValue />
                                            </SelectTrigger>
                                            <SelectContent>
                                                {commissies.map((name) => (
                                                    <SelectItem key={name} value={name}>
                                                        {name}
                                                    </SelectItem>
                                                ))}
                                            </SelectContent>
                                        </Select>
                                    ) : null}
                                </TableCell>
                                <TableCell>
                                    <AmountInput
                                        name={`lines[${index}][debit]`}
                                        label={`${n.line(index + 1)}: ${n.debit}`}
                                        hideLabel
                                        required={false}
                                        defaultCents={row.debit || undefined}
                                        onCents={(cents) => update(row.key, { debit: cents ?? 0 })}
                                    />
                                </TableCell>
                                <TableCell>
                                    <AmountInput
                                        name={`lines[${index}][credit]`}
                                        label={`${n.line(index + 1)}: ${n.credit}`}
                                        hideLabel
                                        required={false}
                                        defaultCents={row.credit || undefined}
                                        onCents={(cents) => update(row.key, { credit: cents ?? 0 })}
                                    />
                                </TableCell>
                                <TableCell>
                                    <Button
                                        type="button"
                                        variant="ghost"
                                        size="icon"
                                        disabled={rows.length <= 2}
                                        aria-label={n.removeLine(index + 1)}
                                        onClick={() =>
                                            setRows((current) => current.filter((other) => other.key !== row.key))
                                        }
                                    >
                                        <Trash2Icon />
                                    </Button>
                                </TableCell>
                            </TableRow>
                        ))}
                    </TableBody>
                </Table>
            </div>
            <div className="flex flex-wrap items-center justify-between gap-4">
                <Button type="button" variant="outline" onClick={addLine}>
                    <PlusIcon data-icon="inline-start" />
                    {n.addLine}
                </Button>
                <p
                    aria-live="polite"
                    className={cn(
                        'flex items-center gap-2 font-medium tabular-nums',
                        !balanced && 'text-muted-foreground',
                    )}
                >
                    {balanced ? (
                        <CircleCheckIcon className="size-4 text-primary" />
                    ) : (
                        <CircleAlertIcon className="size-4" />
                    )}
                    {balanced ? n.balanced : n.differenceOf(money(Math.abs(difference)))}
                </p>
            </div>
            <Actions correcting={false} disabled={!balanced} />
            {concept && <input type="hidden" name="concept" value={concept.id} />}
        </div>
    );
}
