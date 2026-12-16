// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { Link } from '@inertiajs/react';
import { CircleAlertIcon, CircleCheckIcon, InfoIcon, PlusIcon, Trash2Icon, Undo2Icon, UploadIcon } from 'lucide-react';
import { type DragEvent, type KeyboardEvent, type ReactNode, useId, useRef, useState } from 'react';

import { type Account, AccountSearch } from '@/components/AccountSearch';
import { type Numbered, NumberedSelect } from '@/components/numbered-select';
import { type Subkostenplaatsen, SubkostenplaatsSelect } from '@/components/subkostenplaats-select';
import { AmountInput } from '@/components/AmountInput';
import { DatePicker } from '@/components/DatePicker';
import { Page } from '@/components/page';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, FieldDescription, FieldGroup, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs';
import { Textarea } from '@/components/ui/textarea';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip';
import { cn } from 'cn';
import { useFormat, useMessages, validationMessage } from '@/lang';
import type { Messages } from '@/lang/nl';
import receipt from './bon-supermarkt.svg';

type Kind = keyof Messages['newBooking']['kinds'];
type BtwCode = keyof Messages['newBooking']['btwCodes'];

interface MemoriaalLine {
    account: string;
    kostenplaats: string | null;
    debit: number;
    credit: number;
}

/** A split of a receipt or invoice by category, kostenplaats and btw tariff; never a product on it. */
interface MoneyLine {
    account: string;
    kostenplaats: string;
    subkostenplaats?: string | null;
    btw: BtwCode;
    cents: number | null;
}

interface Props {
    kind: Kind;
    accounts: Account[];
    moneyAccounts: { number: string; name: string }[];
    kostenplaatsen: Numbered[];
    subkostenplaatsen: Subkostenplaatsen;
    btw: boolean;
    today: string;
    lines: MoneyLine[];
    memoriaal: { date: string; description: string; lines: MemoriaalLine[] };
    correction: { corrects: string; date: string; description: string; from: string; document: string } | null;
    concept: { id: string; date?: string; description?: string; from?: string } | null;
    document: { name: string; date: string; cents: number } | null;
    errors: Partial<Record<string, string>>;
}

/** Books money out, money in, a transfer between own accounts, or a memoriaal; a correction is one form with a reason. */
export default function NieuweBoeking(props: Props) {
    const t = useMessages();
    const n = t.newBooking;
    const { correction, document } = props;
    const [kind, setKind] = useState<Kind>(props.kind);
    const title = correction ? t.boekingen.correctTitle(correction.corrects) : n.title;

    const form = (current: Kind) => {
        const fields = (
            <form onSubmit={(event) => event.preventDefault()} className="flex flex-col gap-6">
                {correction && (
                    <Alert>
                        <Undo2Icon />
                        <AlertTitle>{n.correcting(correction.corrects)}</AlertTitle>
                        <AlertDescription>{t.boekingen.correctLine}</AlertDescription>
                    </Alert>
                )}
                {current === 'memoriaal' ? (
                    <Memoriaal {...props} />
                ) : current === 'overboeking' ? (
                    <Overboeking {...props} />
                ) : (
                    <Money {...props} kind={current} />
                )}
                {correction && (
                    <Field>
                        <FieldLabel htmlFor="reason">{t.boekingen.reason}</FieldLabel>
                        <Textarea id="reason" name="reason" required aria-describedby="reason-hint" />
                        <FieldDescription id="reason-hint">{n.reasonRequired}</FieldDescription>
                    </Field>
                )}
                {current !== 'memoriaal' && <Actions correcting={Boolean(correction)} />}
            </form>
        );
        return document ? (
            <div className="grid grid-cols-1 items-start gap-6 lg:grid-cols-2">
                <Card className="lg:sticky lg:top-20">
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
                {fields}
            </div>
        ) : (
            <div className="max-w-5xl">{fields}</div>
        );
    };

    return (
        <Page title={title} crumbs={[{ label: t.navigation.boekingen, href: '/_fixtures/boekingen' }]}>
            {correction ? (
                form(kind)
            ) : (
                <Tabs value={kind} onValueChange={(value: Kind) => setKind(value)} className="gap-6">
                    <div className="flex items-center gap-1 sm:self-start">
                        <TabsList
                            aria-label={n.kindLabel}
                            className="grid w-full grid-cols-2 group-data-horizontal/tabs:h-auto sm:flex sm:w-fit"
                        >
                            {(Object.keys(n.kinds) as Kind[]).map((option) => (
                                <TabsTrigger key={option} value={option}>
                                    {n.kinds[option]}
                                </TabsTrigger>
                            ))}
                        </TabsList>
                        <Tooltip>
                            <TooltipTrigger
                                render={<Button variant="ghost" size="icon-sm" aria-label={n.memoriaalInfo} />}
                            >
                                <InfoIcon />
                            </TooltipTrigger>
                            <TooltipContent className="max-w-64">{n.memoriaalInfo}</TooltipContent>
                        </Tooltip>
                    </div>
                    {(Object.keys(n.kinds) as Kind[]).map((option) => (
                        <TabsContent key={option} value={option} className="text-base">
                            {form(option)}
                        </TabsContent>
                    ))}
                </Tabs>
            )}
        </Page>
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
    onValue,
    labelClassName,
    labelledBy,
}: {
    id: string;
    label: string;
    items: { value: string; label: string }[];
    defaultValue?: string;
    name: string;
    onValue?: (value: string) => void;
    labelClassName?: string;
    labelledBy?: string;
}) {
    return (
        <Field>
            <FieldLabel htmlFor={id} className={labelClassName}>
                {label}
            </FieldLabel>
            <Select
                name={name}
                defaultValue={defaultValue ?? items[0]?.value}
                items={items}
                onValueChange={(value: string | null) => value !== null && onValue?.(value)}
            >
                <SelectTrigger id={id} aria-labelledby={labelledBy} className="w-full">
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

/** Picks the receipt or invoice: a click opens the file chooser or the camera, a drop takes the file. */
function DocumentField({ current }: { current?: string }) {
    const n = useMessages().newBooking;
    const id = useId();
    const input = useRef<HTMLInputElement>(null);
    const [name, setName] = useState(current);
    const onDrop = (event: DragEvent<HTMLLabelElement>) => {
        event.preventDefault();
        const files = event.dataTransfer.files;
        if (input.current && files.length > 0) {
            input.current.files = files;
            setName(files[0]?.name);
        }
    };

    return (
        <Field>
            <FieldLabel htmlFor={id}>{n.document}</FieldLabel>
            <label
                onDragOver={(event) => event.preventDefault()}
                onDrop={onDrop}
                className="flex flex-col items-center gap-1 rounded-lg border border-dashed border-input px-4 py-6 text-center transition-colors hover:bg-muted has-focus-visible:border-ring has-focus-visible:ring-[3px] has-focus-visible:ring-ring/50"
            >
                <input
                    ref={input}
                    id={id}
                    name="document"
                    type="file"
                    accept="image/*,application/pdf"
                    capture="environment"
                    className="sr-only"
                    onChange={(event) => setName(event.target.files?.[0]?.name ?? current)}
                />
                <UploadIcon aria-hidden className="size-5 text-muted-foreground" />
                <span className="font-medium">{n.documentPick}</span>
                <span className="text-sm break-all text-muted-foreground">{name ?? n.documentHint}</span>
            </label>
        </Field>
    );
}

function Money({ kind, moneyAccounts, correction, concept, document, today, errors, ...rest }: Props) {
    const t = useMessages();
    const n = t.newBooking;
    const start = correction ?? concept;
    const money = moneyAccounts.map((account) => ({ value: account.number, label: account.name }));
    const error = errors.date && validationMessage(t, errors.date);

    return (
        <FieldGroup>
            {!document && <DocumentField current={correction?.document} />}
            <div className="grid gap-6 sm:grid-cols-2">
                <DatePicker
                    name="date"
                    label={t.common.date}
                    defaultValue={start?.date ?? document?.date ?? today}
                    error={error}
                />
                <SimpleSelect
                    id="from"
                    name="from"
                    label={kind === 'in' ? n.receivedOn : n.paidFrom}
                    items={money}
                    defaultValue={start?.from}
                />
            </div>
            <Lines kind={kind} document={document} {...rest} />
            <Field>
                <FieldLabel htmlFor="description">{t.common.description}</FieldLabel>
                <Input id="description" name="description" defaultValue={start?.description} required />
            </Field>
        </FieldGroup>
    );
}

interface MoneyRow extends MoneyLine {
    key: number;
}

function Lines({
    kind,
    accounts,
    kostenplaatsen,
    subkostenplaatsen,
    btw,
    lines,
    document,
}: Pick<Props, 'kind' | 'accounts' | 'kostenplaatsen' | 'subkostenplaatsen' | 'btw' | 'lines' | 'document'>) {
    const t = useMessages();
    const n = t.newBooking;
    const { money } = useFormat();
    const id = useId();
    const categories = accounts.filter((account) => account.kind === (kind === 'in' ? 'baten' : 'lasten'));
    const [rows, setRows] = useState<MoneyRow[]>(() => lines.map((line, key) => ({ ...line, key })));
    const next = useRef(rows.length);
    // NOTE: no specification governs this: our own design. The total only guides the form in whole
    // cents; the server adds the lines again before it posts (docs/ARCHITECTURE.md 4.12).
    const total = rows.reduce((sum, row) => sum + (row.cents ?? 0), 0);
    const difference = document ? total - document.cents : 0;
    const update = (key: number, change: Partial<MoneyRow>) =>
        setRows((current) => current.map((row) => (row.key === key ? { ...row, ...change } : row)));
    const addLine = () => {
        const key = next.current++;
        setRows((current) => [
            ...current,
            {
                key,
                account: '',
                kostenplaats: current.at(-1)?.kostenplaats ?? kostenplaatsen[0]?.value ?? '',
                btw: 'hoog',
                cents: difference < 0 ? -difference : null,
            },
        ]);
        requestAnimationFrame(() =>
            window.document.getElementById(`${id}-line-${key}`)?.querySelector('input')?.focus(),
        );
    };
    const amountLabel = btw ? n.amountIncl : t.common.amount;
    const columns = subkostenplaatsen
        ? btw
            ? '@3xl:grid-cols-[1.5rem_minmax(0,1.7fr)_minmax(0,1.6fr)_minmax(0,1.3fr)_6rem_9rem_2rem]'
            : '@3xl:grid-cols-[1.5rem_minmax(0,1.7fr)_minmax(0,1.6fr)_minmax(0,1.3fr)_9rem_2rem]'
        : btw
          ? '@3xl:grid-cols-[1.5rem_minmax(0,1.7fr)_minmax(0,1.6fr)_6rem_9rem_2rem]'
          : '@3xl:grid-cols-[1.5rem_minmax(0,1.7fr)_minmax(0,1.6fr)_9rem_2rem]';
    const btwItems = (Object.keys(n.btwCodes) as BtwCode[]).map((code) => ({ value: code, label: n.btwCodes[code] }));

    return (
        <fieldset className="@container flex flex-col gap-4 @3xl:gap-2">
            <legend className="sr-only">{n.lines}</legend>
            <LineHeader
                id={id}
                columns={columns}
                headers={[
                    { key: 'category', label: n.category },
                    { key: 'kostenplaats', label: t.common.kostenplaats },
                    ...(subkostenplaatsen ? [{ key: 'subkostenplaats', label: t.subkostenplaatsen.label }] : []),
                    ...(btw ? [{ key: 'btw', label: n.btw }] : []),
                    { key: 'amount', label: amountLabel, end: true },
                ]}
            />
            {rows.map((row, index) => {
                const rowId = `${id}-line-${row.key}`;
                const named = (column: string) => `${id}-${column} ${rowId}-name`;
                return (
                    <LineRow
                        key={row.key}
                        id={rowId}
                        number={index + 1}
                        columns={columns}
                        onRemove={
                            rows.length > 1
                                ? () => setRows((current) => current.filter((other) => other.key !== row.key))
                                : undefined
                        }
                    >
                        <AccountSearch
                            name={`lines[${index}][account]`}
                            label={n.category}
                            labelClassName="@3xl:sr-only"
                            labelledBy={named('category')}
                            accounts={categories}
                            defaultNumber={row.account || undefined}
                            onAccount={(account) => update(row.key, { account: account?.number ?? '' })}
                        />
                        <NumberedSelect
                            id={`${id}-kostenplaats-${row.key}`}
                            name={`lines[${index}][kostenplaats]`}
                            label={t.common.kostenplaats}
                            labelClassName="@3xl:sr-only"
                            labelledBy={named('kostenplaats')}
                            items={kostenplaatsen}
                            defaultValue={row.kostenplaats}
                            onValue={(kostenplaats) => update(row.key, { kostenplaats, subkostenplaats: null })}
                        />
                        {subkostenplaatsen && (
                            <SubkostenplaatsSelect
                                key={row.kostenplaats}
                                id={`${id}-subkostenplaats-${row.key}`}
                                name={`lines[${index}][subkostenplaats]`}
                                kostenplaats={row.kostenplaats}
                                subkostenplaatsen={subkostenplaatsen}
                                defaultValue={row.subkostenplaats}
                                labelClassName="@3xl:sr-only"
                                labelledBy={named('subkostenplaats')}
                            />
                        )}
                        {btw && (
                            <SimpleSelect
                                id={`${id}-btw-${row.key}`}
                                name={`lines[${index}][btw]`}
                                label={n.btw}
                                labelClassName="@3xl:sr-only"
                                labelledBy={named('btw')}
                                items={btwItems}
                                defaultValue={row.btw}
                            />
                        )}
                        <AmountInput
                            name={`lines[${index}][cents]`}
                            label={amountLabel}
                            labelClassName="@3xl:sr-only"
                            labelledBy={named('amount')}
                            defaultCents={row.cents ?? undefined}
                            onCents={(cents) => update(row.key, { cents })}
                        />
                    </LineRow>
                );
            })}
            <LineFooter columns={columns} addLine={addLine}>
                <dl className="grid grid-cols-[auto_auto] gap-x-6 gap-y-1 text-right tabular-nums">
                    <dt className="text-muted-foreground">{n.total}</dt>
                    <dd className="font-semibold">{money(total)}</dd>
                    {document && (
                        <>
                            <dt className="text-muted-foreground">{n.documentTotal}</dt>
                            <dd>{money(document.cents)}</dd>
                        </>
                    )}
                </dl>
                {document && (
                    <p aria-live="polite" className="flex items-center gap-2 text-sm font-medium">
                        {difference === 0 ? (
                            <CircleCheckIcon aria-hidden className="size-4 text-primary" />
                        ) : (
                            <CircleAlertIcon aria-hidden className="size-4" />
                        )}
                        {difference === 0 ? n.documentMatches : n.documentDiffers(money(Math.abs(difference)))}
                    </p>
                )}
            </LineFooter>
        </fieldset>
    );
}

/** The column headers of the lines, shown once above them when the form has the width for rows. */
function LineHeader({
    id,
    columns,
    headers,
}: {
    id: string;
    columns: string;
    headers: { key: string; label: string; end?: boolean }[];
}) {
    return (
        <div aria-hidden className={cn('hidden gap-3 text-sm font-medium @3xl:grid', columns)}>
            <span />
            {headers.map((header) => (
                <span key={header.key} id={`${id}-${header.key}`} className={cn(header.end && 'text-right')}>
                    {header.label}
                </span>
            ))}
        </div>
    );
}

/**
 * One line: a row under the column headers when the form has the width, otherwise a stack of
 * labelled fields under the line's number. Each field is named by its column and the line.
 */
function LineRow({
    id,
    number,
    columns,
    onRemove,
    children,
}: {
    id: string;
    number: number;
    columns: string;
    onRemove?: () => void;
    children: ReactNode;
}) {
    const n = useMessages().newBooking;
    return (
        <fieldset
            id={id}
            className={cn(
                'grid grid-cols-[minmax(0,1fr)_auto] gap-3 border-t pt-4 *:data-[slot=field]:col-span-full first-of-type:border-t-0 first-of-type:pt-0 @3xl:items-start @3xl:border-t-0 @3xl:pt-0 @3xl:*:data-[slot=field]:col-span-1',
                columns,
            )}
        >
            <legend className="sr-only">{n.line(number)}</legend>
            <span id={`${id}-name`} hidden>
                {n.line(number)}
            </span>
            <span
                aria-hidden
                className="row-start-1 self-center text-sm font-medium text-muted-foreground tabular-nums @3xl:row-start-auto @3xl:h-9 @3xl:leading-9"
            >
                {number}
            </span>
            {children}
            <div className="col-start-2 row-start-1 @3xl:col-start-auto @3xl:row-start-auto">
                {onRemove && (
                    <Button
                        type="button"
                        variant="destructive"
                        size="icon-sm"
                        aria-label={n.removeLine(number)}
                        onClick={onRemove}
                    >
                        <Trash2Icon />
                    </Button>
                )}
            </div>
        </fieldset>
    );
}

/** "Regel toevoegen" under the lines, and the totals under the amount column. */
function LineFooter({ columns, addLine, children }: { columns: string; addLine: () => void; children: ReactNode }) {
    const n = useMessages().newBooking;
    return (
        <div className={cn('grid grid-cols-1 gap-4 border-t pt-4', columns)}>
            <div className="@3xl:col-start-2 @3xl:col-end-[-2]">
                <Button type="button" variant="outline" onClick={addLine}>
                    <PlusIcon data-icon="inline-start" />
                    {n.addLine}
                </Button>
            </div>
            <div className="flex flex-col items-end gap-2 @3xl:col-start-2 @3xl:col-end-[-2]">{children}</div>
        </div>
    );
}

function Overboeking({ moneyAccounts, today }: Props) {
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
                <DatePicker name="date" label={t.common.date} defaultValue={today} />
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

function Memoriaal({ accounts, kostenplaatsen, subkostenplaatsen, memoriaal, concept, today, errors }: Props) {
    const t = useMessages();
    const n = t.newBooking;
    const { money } = useFormat();
    const kindOf = (number: string) => accounts.find((account) => account.number === number)?.kind;
    const start: MemoriaalLine[] =
        memoriaal.lines.length > 0
            ? memoriaal.lines
            : [
                  { account: '', kostenplaats: null, debit: 0, credit: 0 },
                  { account: '', kostenplaats: null, debit: 0, credit: 0 },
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
    const columns = subkostenplaatsen
        ? '@3xl:grid-cols-[1.5rem_minmax(0,1.8fr)_minmax(0,1.5fr)_minmax(0,1.3fr)_8rem_8rem_2rem]'
        : '@3xl:grid-cols-[1.5rem_minmax(0,2fr)_minmax(0,1.3fr)_9rem_9rem_2rem]';

    const update = (key: number, change: Partial<Row>) =>
        setRows((current) => current.map((row) => (row.key === key ? { ...row, ...change } : row)));
    const addLine = () => {
        const key = next.current++;
        setRows((current) => [
            ...current,
            {
                key,
                account: '',
                kostenplaats: null,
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
                        defaultValue={memoriaal.date || today}
                        error={error}
                    />
                    <Field>
                        <FieldLabel htmlFor="description">{t.common.description}</FieldLabel>
                        <Input id="description" name="description" defaultValue={memoriaal.description} required />
                    </Field>
                </div>
            </FieldGroup>
            <fieldset className="@container flex flex-col gap-4 @3xl:gap-2" onKeyDown={onAmountKey}>
                <legend className="sr-only">{n.lines}</legend>
                <LineHeader
                    id={tableId}
                    columns={columns}
                    headers={[
                        { key: 'account', label: n.account },
                        { key: 'kostenplaats', label: t.common.kostenplaats },
                        ...(subkostenplaatsen ? [{ key: 'subkostenplaats', label: t.subkostenplaatsen.label }] : []),
                        { key: 'debit', label: n.debit, end: true },
                        { key: 'credit', label: n.credit, end: true },
                    ]}
                />
                {rows.map((row, index) => {
                    const rowId = `${tableId}-account-${row.key}`;
                    const named = (column: string) => `${tableId}-${column} ${rowId}-name`;
                    return (
                        <LineRow
                            key={row.key}
                            id={rowId}
                            number={index + 1}
                            columns={columns}
                            onRemove={
                                rows.length > 2
                                    ? () => setRows((current) => current.filter((other) => other.key !== row.key))
                                    : undefined
                            }
                        >
                            <AccountSearch
                                name={`lines[${index}][account]`}
                                label={n.account}
                                labelClassName="@3xl:sr-only"
                                labelledBy={named('account')}
                                accounts={accounts}
                                defaultNumber={row.account}
                                onAccount={(account) =>
                                    update(row.key, { account: account?.number ?? '', kind: account?.kind })
                                }
                            />
                            {row.kind === 'baten' || row.kind === 'lasten' ? (
                                <>
                                    <NumberedSelect
                                        id={`${tableId}-kostenplaats-${row.key}`}
                                        name={`lines[${index}][kostenplaats]`}
                                        label={t.common.kostenplaats}
                                        labelClassName="@3xl:sr-only"
                                        labelledBy={named('kostenplaats')}
                                        items={kostenplaatsen}
                                        defaultValue={row.kostenplaats ?? kostenplaatsen[0]?.value}
                                        onValue={(kostenplaats) => update(row.key, { kostenplaats })}
                                    />
                                    {subkostenplaatsen && (
                                        <SubkostenplaatsSelect
                                            key={row.kostenplaats ?? kostenplaatsen[0]?.value}
                                            id={`${tableId}-subkostenplaats-${row.key}`}
                                            name={`lines[${index}][subkostenplaats]`}
                                            kostenplaats={row.kostenplaats ?? kostenplaatsen[0]?.value ?? ''}
                                            subkostenplaatsen={subkostenplaatsen}
                                            labelClassName="@3xl:sr-only"
                                            labelledBy={named('subkostenplaats')}
                                        />
                                    )}
                                </>
                            ) : (
                                <>
                                    <span className="hidden @3xl:block" />
                                    {subkostenplaatsen && <span className="hidden @3xl:block" />}
                                </>
                            )}
                            <AmountInput
                                name={`lines[${index}][debit]`}
                                label={n.debit}
                                labelClassName="@3xl:sr-only"
                                labelledBy={named('debit')}
                                required={false}
                                defaultCents={row.debit || undefined}
                                onCents={(cents) => update(row.key, { debit: cents ?? 0 })}
                            />
                            <AmountInput
                                name={`lines[${index}][credit]`}
                                label={n.credit}
                                labelClassName="@3xl:sr-only"
                                labelledBy={named('credit')}
                                required={false}
                                defaultCents={row.credit || undefined}
                                onCents={(cents) => update(row.key, { credit: cents ?? 0 })}
                            />
                        </LineRow>
                    );
                })}
                <LineFooter columns={columns} addLine={addLine}>
                    <p
                        aria-live="polite"
                        className={cn(
                            'flex items-center gap-2 font-medium tabular-nums',
                            !balanced && 'text-muted-foreground',
                        )}
                    >
                        {balanced ? (
                            <CircleCheckIcon aria-hidden className="size-4 text-primary" />
                        ) : (
                            <CircleAlertIcon aria-hidden className="size-4" />
                        )}
                        {balanced ? n.balanced : n.differenceOf(money(Math.abs(difference)))}
                    </p>
                </LineFooter>
            </fieldset>
            <Actions correcting={false} disabled={!balanced} />
            {concept && <input type="hidden" name="concept" value={concept.id} />}
        </div>
    );
}
