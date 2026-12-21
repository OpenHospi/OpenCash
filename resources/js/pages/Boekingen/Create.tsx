// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, router, usePage } from '@inertiajs/react';
import {
    CircleAlertIcon,
    CircleCheckIcon,
    InfoIcon,
    RepeatIcon,
    TriangleAlertIcon,
    Undo2Icon,
    UploadIcon,
} from 'lucide-react';
import { type DragEvent, type KeyboardEvent, type ReactNode, useId, useRef, useState } from 'react';

import { type Account, AccountSearch } from '@/components/AccountSearch';
import { AssetLine, type AssetSettings } from '@/components/asset-line';
import { type DocumentFile, DocumentPreview } from '@/components/document-preview';
import { AmountInput } from '@/components/AmountInput';
import { type Budgets, BudgetNote } from '@/components/budget-note';
import {
    LineCell,
    LineFooter,
    LineHeader,
    LineRow,
    NoSubCell,
    SimpleSelect,
    SubCell,
} from '@/components/booking-lines';
import { DatePicker } from '@/components/DatePicker';
import { FormDialog } from '@/components/form-dialog';
import { type Numbered, NumberedSelect } from '@/components/numbered-select';
import { Page } from '@/components/page';
import { type Subkostenplaatsen, SubkostenplaatsSelect } from '@/components/subkostenplaats-select';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Button, buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, FieldDescription, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs';
import { Textarea } from '@/components/ui/textarea';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip';
import { type Messages } from '@/lang/nl';
import { useFormat, useMessages, validationMessage } from '@/lang';
import { btwIn } from '@/money';
import { cn } from 'cn';
import { Form, useForm } from '@/lib/form';

type Kind = keyof Messages['newBooking']['kinds'];
type Errors = Partial<Record<string, string>>;
type Rubriek = keyof Messages['rapporten']['rubrieken'];

/** A line of a saved concept; every field may still be empty. */
interface DraftLine {
    account: number | null;
    kostenplaats: number | null;
    subkostenplaats: number | null;
    cents: number | null;
    btw?: 'hoog' | 'laag' | null;
    btw_cents?: number | null;
    debit: number | null;
    credit: number | null;
    /** The rubriek of the aangifte a memoriaal line counts in, kept from the line it corrects. */
    rubriek?: Rubriek | null;
    /** The RGS mutatie code of a memoriaal line on a balans account, kept from the line it corrects. */
    rgs_mutatie?: string | null;
    /** Who owes or is owed the amount of a line on a debiteuren or crediteuren account. */
    relatie?: number | null;
}

/** The form a concept saved, as the server decrypted it. */
interface Draft {
    kind: Kind;
    date: string | null;
    description: string | null;
    from: number | null;
    to: number | null;
    cents: number | null;
    lines: DraftLine[];
    reason?: string | null;
}

interface Props {
    /** The enabled accounts by number. */
    accounts: Account[];
    /** The enabled kas and bank accounts. */
    moneyAccounts: { value: number; number: string; name: string }[];
    /** The active kostenplaatsen by number; the value is the id. */
    kostenplaatsen: Numbered[];
    subkostenplaatsen: Subkostenplaatsen;
    /** The relaties by name; the value is the id. */
    relaties: Numbered[];
    /** The relatie of the last line on each debiteuren or crediteuren account, which a new line proposes. */
    lastRelaties: Record<string, number>;
    /** The date a new booking proposes: today, or the nearest day of the boekjaar shown. */
    date: string;
    /** Whether the vereniging is btw-plichtig on that date, which shows the btw of each line. */
    btw: boolean;
    /** The percent of each tariff on that date, which the form proposes the btw of a line from. */
    tarieven: { hoog: number | null; laag: number | null };
    budgets: Budgets;
    /** The own concept the form goes on with. */
    concept: { id: number; form: Draft } | null;
    /** The entry being corrected, with its lines as a memoriaal. */
    correction: { id: number; number: string; form: Draft } | null;
    /**
     * The document still to link that the booking is made from, shown beside the form, with the date
     * and the amount in cents its uploader typed.
     */
    document:
        | (DocumentFile & {
              date: string | null;
              cents: number | null;
              /** The memoriaal OpenCash proposes for an e-invoice, and whether its VAT is shifted. */
              purchase?: { form: Draft; reverseCharge: 'proposed' | 'open' | null };
          })
        | null;
    /** The recurring booking whose due booking the form books, dated on its due date. */
    recurring: { id: number; form: Draft } | null;
    /** The form of an entry to copy, as a memoriaal on the proposed date. */
    copy: Draft | null;
    /** Whether the user may save the form as a recurring booking: only the penningmeester. */
    canRepeat: boolean;
    /** The activeringsgrens and afschrijvingstermijn, for a line on an asset account. */
    assetSettings: AssetSettings;
}

const BOEKINGEN = '/boekingen';
const CONCEPTEN = '/boekingen/concepten';

/** Turns an id of the server into the value a select submits. */
const field = (id: number | null | undefined) => (id === null || id === undefined ? undefined : String(id));

/** Starts a booking of `kind` from a document on its typed date, with one line of its typed amount. */
const fromDocument = (document: Props['document'], kind: Kind): Draft | null =>
    document && {
        kind,
        date: document.date,
        description: null,
        from: null,
        to: null,
        cents: document.cents,
        lines:
            document.cents === null || kind === 'memoriaal' || kind === 'overboeking'
                ? []
                : [
                      {
                          account: null,
                          kostenplaats: null,
                          subkostenplaats: null,
                          cents: document.cents,
                          debit: null,
                          credit: null,
                      },
                  ],
    };

/** Books money out, money in, a transfer between own accounts, or a memoriaal (docs/ARCHITECTURE.md 4.12). */
export default function Create(props: Props) {
    const t = useMessages();
    const n = t.newBooking;
    const { concept, recurring } = props;
    const start = concept?.form ?? recurring?.form ?? props.copy ?? props.document?.purchase?.form;
    const [kind, setKind] = useState<Kind>(start?.kind ?? 'uit');
    const [adding, setAdding] = useState<string | null>(null);
    const kinds = Object.keys(n.kinds) as Kind[];
    const withNew = { ...props, onNewSubkostenplaats: setAdding };
    const startOf = (option: Kind) =>
        start ? (start.kind === option ? start : null) : fromDocument(props.document, option);
    const { correction } = props;

    if (correction) {
        return (
            <Page
                title={t.boekingen.correctTitle(correction.number)}
                crumbs={[
                    { label: t.navigation.boekingen, href: BOEKINGEN },
                    { label: t.boeking.title(correction.number), href: `${BOEKINGEN}/${correction.id}` },
                ]}
            >
                <Form
                    action={`${BOEKINGEN}/${correction.id}/correctie`}
                    method="post"
                    className="flex max-w-5xl flex-col gap-6 text-base"
                >
                    {({ errors, processing }) => (
                        <>
                            <Alert>
                                <Undo2Icon />
                                <AlertTitle>{n.correcting(correction.number)}</AlertTitle>
                                <AlertDescription>{t.boekingen.correctLine}</AlertDescription>
                            </Alert>
                            <Memoriaal
                                {...withNew}
                                start={correction.form}
                                errors={errors}
                                processing={processing}
                                reason={<Reason error={messageOf(t, errors.reason)} />}
                            />
                        </>
                    )}
                </Form>
                {adding !== null && (
                    <NewSubkostenplaats
                        kostenplaats={props.kostenplaatsen.find((item) => item.value === adding)}
                        onClose={() => setAdding(null)}
                    />
                )}
            </Page>
        );
    }

    const tabs = (
        <Tabs value={kind} onValueChange={(value: Kind) => setKind(value)} className="gap-6">
            <div className="flex min-w-0 items-center gap-2 sm:self-start">
                {/* A phone gets the four kinds in two rows, so no label is cut off. */}
                <TabsList
                    aria-label={n.kindLabel}
                    className="grid flex-1 grid-cols-2 group-data-horizontal/tabs:h-auto sm:inline-flex sm:max-w-full sm:flex-none sm:justify-start sm:overflow-x-auto sm:scroll-fade-x sm:group-data-horizontal/tabs:h-9"
                >
                    {kinds.map((option) => (
                        <TabsTrigger key={option} value={option} className="h-8 sm:h-[calc(100%-1px)]">
                            {n.kinds[option]}
                        </TabsTrigger>
                    ))}
                </TabsList>
                <Tooltip>
                    <TooltipTrigger
                        render={
                            <Button variant="ghost" size="icon-sm" className="shrink-0" aria-label={n.memoriaalInfo} />
                        }
                    >
                        <InfoIcon />
                    </TooltipTrigger>
                    <TooltipContent className="max-w-64">{n.memoriaalInfo}</TooltipContent>
                </Tooltip>
            </div>
            {kinds.map((option) => (
                <TabsContent key={option} value={option} className="max-w-5xl text-base">
                    <Form action={BOEKINGEN} method="post" className="flex flex-col gap-6">
                        {({ errors, processing }) => (
                            <>
                                <input type="hidden" name="kind" value={option} />
                                {concept && <input type="hidden" name="concept" value={concept.id} />}
                                {recurring && <input type="hidden" name="recurring" value={recurring.id} />}
                                {props.document ? (
                                    <>
                                        <input type="hidden" name="document" value={props.document.id} />
                                        <FieldError>{messageOf(t, errors.document)}</FieldError>
                                        {props.document.purchase?.reverseCharge && (
                                            <Alert>
                                                <InfoIcon />
                                                <AlertDescription>
                                                    {props.document.purchase.reverseCharge === 'proposed'
                                                        ? n.reverseChargeProposed
                                                        : n.reverseCharge}
                                                </AlertDescription>
                                            </Alert>
                                        )}
                                    </>
                                ) : (
                                    <DocumentField error={messageOf(t, errors.files)} />
                                )}
                                {option === 'memoriaal' ? (
                                    <Memoriaal
                                        {...withNew}
                                        start={startOf(option)}
                                        errors={errors}
                                        processing={processing}
                                    />
                                ) : (
                                    <>
                                        {option === 'overboeking' ? (
                                            <Overboeking {...props} start={startOf(option)} errors={errors} />
                                        ) : (
                                            <Money {...withNew} kind={option} start={startOf(option)} errors={errors} />
                                        )}
                                        <Actions
                                            concept={concept?.id}
                                            disabled={processing}
                                            repeat={props.canRepeat && !recurring}
                                        />
                                    </>
                                )}
                            </>
                        )}
                    </Form>
                </TabsContent>
            ))}
        </Tabs>
    );

    return (
        <Page title={n.title} crumbs={[{ label: t.navigation.boekingen, href: BOEKINGEN }]}>
            {props.document ? (
                <div className="grid grid-cols-1 items-start gap-6 lg:grid-cols-[minmax(0,2fr)_minmax(0,3fr)]">
                    <Card className="lg:sticky lg:top-20">
                        <CardHeader>
                            <CardTitle className="truncate text-base">{props.document.name}</CardTitle>
                        </CardHeader>
                        <CardContent>
                            <DocumentPreview document={props.document} />
                        </CardContent>
                    </Card>
                    {tabs}
                </div>
            ) : (
                tabs
            )}
            {adding !== null && (
                <NewSubkostenplaats
                    kostenplaats={props.kostenplaatsen.find((item) => item.value === adding)}
                    onClose={() => setAdding(null)}
                />
            )}
        </Page>
    );
}

/** Picks the receipt or invoice: a click opens the file chooser or the camera, a drop takes the file. */
function DocumentField({ error }: { error?: string }) {
    const n = useMessages().newBooking;
    const id = useId();
    const input = useRef<HTMLInputElement>(null);
    const [name, setName] = useState<string>();
    const onDrop = (event: DragEvent<HTMLLabelElement>) => {
        event.preventDefault();
        const files = event.dataTransfer.files;
        if (input.current && files.length > 0) {
            input.current.files = files;
            setName(files[0]?.name);
        }
    };

    return (
        <Field data-invalid={error ? true : undefined}>
            <FieldLabel htmlFor={id}>{n.document}</FieldLabel>
            <label
                onDragOver={(event) => event.preventDefault()}
                onDrop={onDrop}
                className="flex flex-col items-center gap-1 rounded-lg border border-dashed border-input px-4 py-6 text-center transition-colors hover:bg-muted has-focus-visible:border-ring has-focus-visible:ring-[3px] has-focus-visible:ring-ring/50"
            >
                <input
                    ref={input}
                    id={id}
                    name="files"
                    type="file"
                    accept="image/jpeg,image/png,image/webp,image/heic,image/heif,application/pdf"
                    className="sr-only"
                    aria-invalid={error ? true : undefined}
                    onChange={(event) => setName(event.target.files?.[0]?.name)}
                />
                <UploadIcon aria-hidden className="size-5 text-muted-foreground" />
                <span className="font-medium">{n.documentPick}</span>
                <span className="text-sm break-all text-muted-foreground">{name ?? n.documentHint}</span>
            </label>
            <FieldError>{error}</FieldError>
        </Field>
    );
}

interface FormProps extends Props {
    /** The concept's form when it was saved on this tab. */
    start: Draft | null;
    errors: Errors;
    onNewSubkostenplaats: (kostenplaats: string) => void;
}

/** Turns a message key of the server into its text in the page's language. */
const messageOf = (t: Messages, key: string | undefined) => (key === undefined ? undefined : validationMessage(t, key));

/** The message of the server for a field, in the page's language. */
function useError(errors: Errors) {
    const t = useMessages();
    return (field: string) => messageOf(t, errors[field]);
}

/** The required reason of a correction, kept with the reversal and the corrected entry. */
function Reason({ error }: { error?: string }) {
    const t = useMessages();
    return (
        <Field data-invalid={error ? true : undefined}>
            <FieldLabel htmlFor="reason">{t.boekingen.reason}</FieldLabel>
            <Textarea
                id="reason"
                name="reason"
                maxLength={500}
                required
                aria-invalid={error ? true : undefined}
                aria-describedby="reason-hint"
            />
            <FieldDescription id="reason-hint">{t.newBooking.reasonRequired}</FieldDescription>
            <FieldError>{error}</FieldError>
        </Field>
    );
}

/**
 * Boeken, Bewaren als concept, Herhalen and Annuleren; a concept keeps whatever the form holds,
 * filled in or not. A correction is posted at once, never saved as a concept or repeated.
 */
function Actions({
    concept,
    disabled,
    correcting = false,
    repeat = false,
}: {
    concept?: number;
    disabled: boolean;
    correcting?: boolean;
    /** Whether Herhalen saves the form as a recurring booking. */
    repeat?: boolean;
}) {
    const t = useMessages();
    const [saving, setSaving] = useState(false);
    const [repeating, setRepeating] = useState<HTMLFormElement | null>(null);
    const save = (form: HTMLFormElement | null) => {
        if (!form) return;
        const data = new FormData(form);
        const options = { preserveScroll: true, onStart: () => setSaving(true), onFinish: () => setSaving(false) };
        if (concept === undefined) {
            router.post(CONCEPTEN, data, options);
        } else {
            router.put(`${CONCEPTEN}/${concept}`, data, options);
        }
    };
    return (
        <div className="flex flex-wrap gap-2">
            <Button type="submit" disabled={disabled || saving}>
                {correcting ? t.boekingen.correctSubmit : t.newBooking.book}
            </Button>
            {!correcting && (
                <Button
                    type="button"
                    variant="outline"
                    disabled={saving}
                    onClick={(event) => save(event.currentTarget.form)}
                >
                    {t.boekingen.saveConcept}
                </Button>
            )}
            {repeat && (
                <Button type="button" variant="outline" onClick={(event) => setRepeating(event.currentTarget.form)}>
                    <RepeatIcon data-icon="inline-start" />
                    {t.recurring.repeat}
                </Button>
            )}
            {repeating && <Repeat booking={repeating} onClose={() => setRepeating(null)} />}
            <Link href={BOEKINGEN} className={buttonVariants({ variant: 'ghost' })}>
                {t.common.cancel}
            </Link>
        </div>
    );
}

/**
 * Asks how often the booking comes back, until when, and from which IBAN its bank line comes,
 * then saves the booking form as a recurring booking whose first date is the form's date.
 */
function Repeat({ booking, onClose }: { booking: HTMLFormElement; onClose: () => void }) {
    const t = useMessages();
    const r = t.recurring;
    const errors = usePage().props.errors as Errors;
    const fields = useRef<HTMLDivElement>(null);
    const [every, setEvery] = useState('monthly');
    const [processing, setProcessing] = useState(false);
    const submit = () => {
        const data = new FormData(booking);
        const own = fields.current?.closest('form');
        if (own) {
            for (const [key, value] of new FormData(own)) {
                if (value !== '') data.set(key, value);
            }
        }
        data.set('interval', every);
        router.post('/boekingen/terugkerend', data, {
            preserveScroll: true,
            onStart: () => setProcessing(true),
            onFinish: () => setProcessing(false),
        });
    };
    return (
        <FormDialog
            open
            onOpenChange={(open) => !open && onClose()}
            title={r.repeatTitle}
            line={r.repeatLine}
            submit={r.save}
            disabled={processing}
            onSubmit={submit}
        >
            <div ref={fields} className="contents">
                <SimpleSelect
                    id="recurring-interval"
                    label={r.interval}
                    items={(['monthly', 'quarterly', 'yearly'] as const).map((value) => ({
                        value,
                        label: r.intervals[value],
                    }))}
                    defaultValue={every}
                    onValue={setEvery}
                    error={messageOf(t, errors.interval)}
                />
                <DatePicker name="ends_on" label={r.endsOn} error={messageOf(t, errors.ends_on)} />
                <Field data-invalid={errors.iban ? true : undefined}>
                    <FieldLabel htmlFor="recurring-iban">{r.iban}</FieldLabel>
                    <Input
                        id="recurring-iban"
                        name="iban"
                        autoComplete="off"
                        spellCheck={false}
                        aria-invalid={errors.iban ? true : undefined}
                    />
                    <FieldError>{messageOf(t, errors.iban)}</FieldError>
                </Field>
            </div>
        </FormDialog>
    );
}

function Description({
    error,
    defaultValue,
    onValue,
}: {
    error?: string;
    defaultValue?: string | null;
    onValue?: (description: string) => void;
}) {
    const t = useMessages();
    return (
        <Field data-invalid={error ? true : undefined}>
            <FieldLabel htmlFor="description">{t.common.description}</FieldLabel>
            <Input
                id="description"
                name="description"
                defaultValue={defaultValue ?? undefined}
                maxLength={500}
                required
                aria-invalid={error ? true : undefined}
                onChange={onValue && ((event) => onValue(event.currentTarget.value))}
            />
            <FieldError>{error}</FieldError>
        </Field>
    );
}

interface MoneyRow {
    key: number;
    account: string;
    kostenplaats: string;
    subkostenplaats?: string;
    cents: number | null;
    btw: BtwCode;
    /** The btw amount the penningmeester typed from the invoice, or null for the proposal. */
    btwCents: number | null;
    btwTyped: boolean;
    /** Counts the proposals the btw field showed, so it shows the next one afresh. */
    btwVersion: number;
    /** Counts the times a hint moved the line to another account, so the picker shows it. */
    accountVersion: number;
    /** The name of the asset the line makes, or null while it follows the description. */
    assetName: string | null;
    assetLife: string;
}

type BtwCode = keyof Messages['newBooking']['btwCodes'];

/** The number of the account an id names, for the account picker. */
const numberOf = (accounts: Account[], id: number | null) =>
    accounts.find((account) => account.value === id)?.number ?? '';

function Money({
    kind,
    accounts,
    moneyAccounts,
    kostenplaatsen,
    subkostenplaatsen,
    btw,
    tarieven,
    budgets,
    date,
    document,
    start,
    errors,
    onNewSubkostenplaats,
    assetSettings,
}: FormProps & { kind: 'uit' | 'in' }) {
    const t = useMessages();
    const n = t.newBooking;
    const { money } = useFormat();
    const error = useError(errors);
    const id = useId();
    const initialBtw: BtwCode = btw ? 'hoog' : 'geen';
    const btwItems = (Object.keys(n.btwCodes) as BtwCode[]).map((code) => ({ value: code, label: n.btwCodes[code] }));
    const amountLabel = btw ? n.amountIncl : t.common.amount;
    const life = assetSettings.afschrijvingstermijn === null ? '' : String(assetSettings.afschrijvingstermijn);
    const untyped = { btwCents: null, btwTyped: false, btwVersion: 0 };
    const fresh = { accountVersion: 0, assetName: null, assetLife: life };
    const categories = accounts.filter(
        (account) => account.kind === (kind === 'in' ? 'baten' : 'lasten') || (kind === 'uit' && account.asset),
    );
    const [description, setDescription] = useState(start?.description ?? '');
    const first = kostenplaatsen[0]?.value ?? '';
    const [rows, setRows] = useState<MoneyRow[]>(() =>
        start && start.lines.length > 0
            ? start.lines.map((line, key) => ({
                  key,
                  account: numberOf(accounts, line.account),
                  kostenplaats: field(line.kostenplaats) ?? first,
                  subkostenplaats: field(line.subkostenplaats),
                  cents: line.cents,
                  btw: line.btw ?? 'geen',
                  btwCents: line.btw_cents ?? null,
                  btwTyped: line.btw_cents !== null && line.btw_cents !== undefined,
                  btwVersion: 0,
                  ...fresh,
              }))
            : [{ ...untyped, ...fresh, key: 0, account: '', kostenplaats: first, cents: null, btw: initialBtw }],
    );
    const next = useRef(rows.length);
    // NOTE: no specification governs this: our own design. The total and what it misses of the
    // document only guide the form in whole cents; the server adds the lines again before it posts
    // (docs/ARCHITECTURE.md 4.12).
    const total = rows.reduce((sum, row) => sum + (row.cents ?? 0), 0);
    const documentCents = document?.cents ?? null;
    const missing = documentCents === null ? null : documentCents - total;
    const update = (key: number, change: Partial<MoneyRow>) =>
        setRows((current) => current.map((row) => (row.key === key ? { ...row, ...change } : row)));
    // A new amount or tariff shows a new proposal, unless the line keeps an amount typed from the invoice.
    const reprice = (key: number, change: Partial<MoneyRow>) =>
        setRows((current) =>
            current.map((row) =>
                row.key !== key
                    ? row
                    : row.btwTyped && row.btwCents !== null && change.btw !== 'geen'
                      ? { ...row, ...change }
                      : { ...row, ...change, ...untyped, btwVersion: row.btwVersion + 1 },
            ),
        );
    const proposal = (row: MoneyRow) => {
        const percent = row.btw === 'geen' ? null : tarieven[row.btw];
        return percent === null || row.cents === null ? null : btwIn(row.cents, percent);
    };
    const btwOf = (row: MoneyRow) =>
        btw && row.btw !== 'geen' ? ((row.btwTyped ? row.btwCents : proposal(row)) ?? 0) : 0;
    // NOTE: no specification governs this: our own design. The warning only guides the form; the
    // server compares the typed amount with its own and asks for the reason again.
    const differing = rows.flatMap((row, index) => {
        const proposed = proposal(row);
        return row.btwTyped && row.btwCents !== null && proposed !== null && Math.abs(row.btwCents - proposed) > 1
            ? [{ line: index + 1, difference: Math.abs(row.btwCents - proposed) }]
            : [];
    });
    const addLine = () => {
        const key = next.current++;
        setRows((current) => [
            ...current,
            {
                ...untyped,
                ...fresh,
                key,
                account: '',
                kostenplaats: current.at(-1)?.kostenplaats ?? first,
                cents: missing !== null && missing > 0 ? missing : null,
                btw: current.at(-1)?.btw ?? initialBtw,
            },
        ]);
        requestAnimationFrame(() =>
            window.document.getElementById(`${id}-line-${key}`)?.querySelector('input')?.focus(),
        );
    };
    const accountOf = (row: MoneyRow) => categories.find((account) => account.number === row.account);
    const subsOf = (kostenplaats: string) => (subkostenplaatsen?.[kostenplaats]?.length ?? 0) > 0;
    const withSubs = rows.some((row) => !accountOf(row)?.asset && subsOf(row.kostenplaats));
    const columns = withSubs
        ? btw
            ? '@3xl:grid-cols-[1.5rem_minmax(0,1.7fr)_minmax(0,1.6fr)_minmax(0,1.3fr)_6rem_8rem_7rem_2rem]'
            : '@3xl:grid-cols-[1.5rem_minmax(0,1.7fr)_minmax(0,1.6fr)_minmax(0,1.3fr)_9rem_2rem]'
        : btw
          ? '@3xl:grid-cols-[1.5rem_minmax(0,1.7fr)_minmax(0,1.6fr)_6rem_9rem_7rem_2rem]'
          : '@3xl:grid-cols-[1.5rem_minmax(0,1.7fr)_minmax(0,1.6fr)_9rem_2rem]';
    const items = moneyAccounts.map((account) => ({ value: String(account.value), label: account.name }));

    return (
        <FieldGroup>
            <div className="grid gap-6 sm:grid-cols-2">
                <DatePicker
                    name="date"
                    label={t.common.date}
                    defaultValue={start?.date ?? date}
                    error={error('date')}
                />
                <SimpleSelect
                    id={`${id}-from`}
                    name="from"
                    label={kind === 'in' ? n.receivedOn : n.paidFrom}
                    items={items}
                    defaultValue={field(start?.from)}
                    error={error('from')}
                />
            </div>
            <fieldset className="@container flex flex-col gap-4 @3xl:gap-2">
                <legend className="sr-only">{n.lines}</legend>
                <LineHeader
                    id={id}
                    columns={columns}
                    headers={[
                        { key: 'category', label: n.category },
                        { key: 'kostenplaats', label: t.common.kostenplaats },
                        ...(withSubs ? [{ key: 'subkostenplaats', label: t.subkostenplaatsen.label }] : []),
                        ...(btw ? [{ key: 'btw', label: n.btw }] : []),
                        { key: 'amount', label: amountLabel, end: true },
                        ...(btw ? [{ key: 'btwAmount', label: n.btwAmount, end: true }] : []),
                    ]}
                />
                {rows.map((row, index) => {
                    const rowId = `${id}-line-${row.key}`;
                    const named = (column: string) => `${id}-${column} ${rowId}-name`;
                    const path = (name: string) => `lines.${index}.${name}`;
                    const proposed = proposal(row);
                    const amount = (
                        <LineCell span={btw ? 'third' : 'thirdEndTop'}>
                            <AmountInput
                                name={`lines[${index}][cents]`}
                                defaultCents={row.cents ?? undefined}
                                label={amountLabel}
                                labelClassName="@3xl:sr-only"
                                labelledBy={named('amount')}
                                error={
                                    error(path('cents')) ??
                                    error(path('kostenplaats')) ??
                                    error(path('subkostenplaats'))
                                }
                                onCents={(cents) => reprice(row.key, { cents })}
                            />
                        </LineCell>
                    );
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
                            <LineCell span={btw ? 'half' : 'third'}>
                                <AccountSearch
                                    key={row.accountVersion}
                                    name={`lines[${index}][account]`}
                                    label={n.category}
                                    labelClassName="@3xl:sr-only"
                                    labelledBy={named('category')}
                                    accounts={categories}
                                    defaultNumber={row.account || undefined}
                                    error={error(path('account'))}
                                    onAccount={(account) => update(row.key, { account: account?.number ?? '' })}
                                />
                            </LineCell>
                            <LineCell span={btw ? 'half' : 'third'}>
                                <NumberedSelect
                                    id={`${id}-kostenplaats-${row.key}`}
                                    name={`lines[${index}][kostenplaats]`}
                                    label={t.common.kostenplaats}
                                    labelClassName="@3xl:sr-only"
                                    labelledBy={named('kostenplaats')}
                                    items={kostenplaatsen}
                                    defaultValue={row.kostenplaats}
                                    onValue={(kostenplaats) => update(row.key, { kostenplaats })}
                                />
                            </LineCell>
                            {subkostenplaatsen && !accountOf(row)?.asset && subsOf(row.kostenplaats) ? (
                                <SubCell span={btw ? 'halfEnd' : 'thirdMid'}>
                                    <SubkostenplaatsSelect
                                        key={row.kostenplaats}
                                        id={`${id}-subkostenplaats-${row.key}`}
                                        name={`lines[${index}][subkostenplaats]`}
                                        kostenplaats={row.kostenplaats}
                                        subkostenplaatsen={subkostenplaatsen}
                                        defaultValue={row.subkostenplaats}
                                        labelClassName="@3xl:sr-only"
                                        labelledBy={named('subkostenplaats')}
                                        onNew={() => onNewSubkostenplaats(row.kostenplaats)}
                                    />
                                </SubCell>
                            ) : (
                                withSubs && <NoSubCell />
                            )}
                            {!btw && amount}
                            {btw && (
                                <>
                                    <LineCell span="thirdStart">
                                        <SimpleSelect
                                            id={`${id}-btw-${row.key}`}
                                            label={n.btw}
                                            labelClassName="@3xl:sr-only"
                                            labelledBy={named('btw')}
                                            items={btwItems}
                                            defaultValue={row.btw}
                                            error={error(path('btw'))}
                                            onValue={(code) => {
                                                const chosen = btwItems.find((item) => item.value === code);
                                                if (chosen) reprice(row.key, { btw: chosen.value });
                                            }}
                                        />
                                        <input
                                            type="hidden"
                                            name={`lines[${index}][btw]`}
                                            value={row.btw === 'geen' ? '' : row.btw}
                                        />
                                    </LineCell>
                                    {amount}
                                    <LineCell span="third">
                                        {row.btw === 'geen' || (proposed === null && !row.btwTyped) ? null : (
                                            <AmountInput
                                                key={row.btwVersion}
                                                name={row.btwTyped ? `lines[${index}][btw_cents]` : undefined}
                                                defaultCents={(row.btwTyped ? row.btwCents : proposed) ?? undefined}
                                                label={n.btwAmount}
                                                labelClassName="@3xl:sr-only"
                                                labelledBy={named('btwAmount')}
                                                required={false}
                                                error={error(path('btw_cents'))}
                                                onCents={(cents) =>
                                                    update(row.key, { btwCents: cents, btwTyped: true })
                                                }
                                            />
                                        )}
                                    </LineCell>
                                </>
                            )}
                            <AssetLine
                                id={rowId}
                                field={`lines[${index}][asset]`}
                                account={accountOf(row)}
                                cents={row.cents === null ? null : row.cents - btwOf(row)}
                                settings={assetSettings}
                                accounts={categories}
                                asset={{ name: row.assetName ?? description, life: row.assetLife }}
                                onAsset={(asset) => update(row.key, { assetName: asset.name, assetLife: asset.life })}
                                onSwitch={(account) =>
                                    update(row.key, {
                                        account: account.number,
                                        accountVersion: row.accountVersion + 1,
                                    })
                                }
                                errors={{ name: error(path('asset.name')), life: error(path('asset.life')) }}
                                className="col-span-full @3xl:col-start-2 @3xl:col-end-[-2]"
                            />
                        </LineRow>
                    );
                })}
                <LineFooter addLine={addLine}>
                    <dl className="grid grid-cols-[auto_auto] gap-x-6 gap-y-1 text-right tabular-nums">
                        <dt className="text-muted-foreground">{n.total}</dt>
                        <dd className="font-semibold">{money(total)}</dd>
                        {documentCents !== null && (
                            <>
                                <dt className="text-muted-foreground">{n.documentTotal}</dt>
                                <dd>{money(documentCents)}</dd>
                            </>
                        )}
                    </dl>
                    {missing !== null && (
                        <p aria-live="polite" className="flex items-center gap-1.5 text-sm">
                            {missing === 0 ? (
                                <>
                                    <CircleCheckIcon className="size-4" aria-hidden />
                                    {n.documentMatches}
                                </>
                            ) : (
                                <>
                                    <CircleAlertIcon className="size-4 text-destructive" aria-hidden />
                                    {n.documentDiffers(money(Math.abs(missing)))}
                                </>
                            )}
                        </p>
                    )}
                    {error('lines') && <p className="text-sm text-destructive">{error('lines')}</p>}
                </LineFooter>
            </fieldset>
            {kind === 'uit' && (
                <BudgetNote
                    budgets={budgets}
                    kostenplaatsen={kostenplaatsen}
                    added={rows
                        .filter((row) => !accountOf(row)?.asset)
                        .map((row) => ({ kostenplaats: row.kostenplaats, cents: (row.cents ?? 0) - btwOf(row) }))}
                />
            )}
            {differing.length > 0 && (
                <Alert>
                    <TriangleAlertIcon />
                    <AlertTitle>{n.btwDiffers}</AlertTitle>
                    <AlertDescription>
                        {differing.map(({ line, difference }) => (
                            <p key={line}>{n.btwDiffersLine(line, money(difference))}</p>
                        ))}
                    </AlertDescription>
                </Alert>
            )}
            {(differing.length > 0 || errors.reason !== undefined) && (
                <Field data-invalid={errors.reason ? true : undefined}>
                    <FieldLabel htmlFor={`${id}-reason`}>{n.btwReason}</FieldLabel>
                    <Textarea
                        id={`${id}-reason`}
                        name="reason"
                        maxLength={500}
                        required
                        defaultValue={start?.reason ?? undefined}
                        aria-invalid={errors.reason ? true : undefined}
                    />
                    <FieldError>{error('reason')}</FieldError>
                </Field>
            )}
            <Description error={error('description')} defaultValue={start?.description} onValue={setDescription} />
        </FieldGroup>
    );
}

function Overboeking({ moneyAccounts, date, start, errors }: Props & { start: Draft | null; errors: Errors }) {
    const t = useMessages();
    const n = t.newBooking;
    const error = useError(errors);
    const items = moneyAccounts.map((account) => ({ value: String(account.value), label: account.name }));

    return (
        <FieldGroup>
            <div className="grid gap-6 sm:grid-cols-2">
                <SimpleSelect
                    id="from"
                    name="from"
                    label={n.from}
                    items={items}
                    defaultValue={field(start?.from)}
                    error={error('from')}
                />
                <SimpleSelect
                    id="to"
                    name="to"
                    label={n.to}
                    items={items}
                    defaultValue={field(start?.to) ?? items[1]?.value}
                    error={error('to')}
                />
            </div>
            <div className="grid gap-6 sm:grid-cols-2">
                <DatePicker
                    name="date"
                    label={t.common.date}
                    defaultValue={start?.date ?? date}
                    error={error('date')}
                />
                <AmountInput
                    name="cents"
                    label={t.common.amount}
                    defaultCents={start?.cents ?? undefined}
                    error={error('cents')}
                />
            </div>
            <Description error={error('description')} defaultValue={start?.description} />
        </FieldGroup>
    );
}

interface Row {
    key: number;
    account: string;
    kind?: Account['kind'];
    kostenplaats: string;
    subkostenplaats?: string;
    debit: number;
    credit: number;
    rubriek?: Rubriek;
    /** The mutatie code with the account it belongs to; it goes when the account changes. */
    mutatie?: { account: string; code: string };
    openItems?: boolean;
    relatie?: string;
}

function Memoriaal({
    accounts,
    budgets,
    kostenplaatsen,
    subkostenplaatsen,
    relaties,
    lastRelaties,
    date,
    start,
    concept,
    recurring,
    canRepeat,
    errors,
    processing,
    onNewSubkostenplaats,
    reason,
}: FormProps & { processing: boolean; reason?: ReactNode }) {
    const t = useMessages();
    const n = t.newBooking;
    const { money } = useFormat();
    const error = useError(errors);
    const first = kostenplaatsen[0]?.value ?? '';
    const empty = (key: number): Row => ({ key, account: '', kostenplaats: first, debit: 0, credit: 0 });
    const [rows, setRows] = useState<Row[]>(() =>
        start && start.lines.length > 0
            ? start.lines.map((line, key) => {
                  const account = accounts.find((item) => item.value === line.account);
                  return {
                      key,
                      account: account?.number ?? '',
                      kind: account?.kind,
                      openItems: account?.openItems,
                      relatie: field(line.relatie),
                      kostenplaats: field(line.kostenplaats) ?? first,
                      subkostenplaats: field(line.subkostenplaats),
                      debit: line.debit ?? 0,
                      credit: line.credit ?? 0,
                      rubriek: line.rubriek ?? undefined,
                      mutatie:
                          account && line.rgs_mutatie ? { account: account.number, code: line.rgs_mutatie } : undefined,
                  };
              })
            : [empty(0), empty(1)],
    );
    const next = useRef(rows.length);
    const tableId = useId();
    // NOTE: no specification governs this: our own design. The difference only guides the form in
    // whole cents; the server checks the balance again before it posts (docs/ARCHITECTURE.md 4.12).
    const difference = rows.reduce((sum, row) => sum + row.debit - row.credit, 0);
    const balanced = difference === 0 && rows.some((row) => row.debit > 0);
    const subsOf = (row: Row) =>
        (row.kind === 'baten' || row.kind === 'lasten') && (subkostenplaatsen?.[row.kostenplaats]?.length ?? 0) > 0;
    const withSubs = rows.some(subsOf);
    const columns = withSubs
        ? '@3xl:grid-cols-[1.5rem_minmax(0,1.8fr)_minmax(0,1.5fr)_minmax(0,1.3fr)_8rem_8rem_2rem]'
        : '@3xl:grid-cols-[1.5rem_minmax(0,2fr)_minmax(0,1.3fr)_9rem_9rem_2rem]';
    const update = (key: number, change: Partial<Row>) =>
        setRows((current) => current.map((row) => (row.key === key ? { ...row, ...change } : row)));
    const addLine = () => {
        const key = next.current++;
        setRows((current) => [
            ...current,
            { ...empty(key), debit: difference < 0 ? -difference : 0, credit: difference > 0 ? difference : 0 },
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
        <>
            <FieldGroup>
                <div className="grid gap-6 sm:grid-cols-2">
                    <DatePicker
                        name="date"
                        label={t.common.date}
                        defaultValue={start?.date ?? date}
                        error={error('date')}
                    />
                    <Description error={error('description')} defaultValue={start?.description} />
                </div>
            </FieldGroup>
            <fieldset className="@container flex flex-col gap-4 @3xl:gap-2" onKeyDown={onAmountKey}>
                <legend className="sr-only">{n.lines}</legend>
                <LineHeader
                    id={tableId}
                    columns={columns}
                    headers={[
                        { key: 'account', label: n.account },
                        {
                            key: 'kostenplaats',
                            label: rows.some((row) => row.openItems) ? n.kostenplaatsOrRelatie : t.common.kostenplaats,
                        },
                        ...(withSubs ? [{ key: 'subkostenplaats', label: t.subkostenplaatsen.label }] : []),
                        { key: 'debit', label: n.debit, end: true },
                        { key: 'credit', label: n.credit, end: true },
                    ]}
                />
                {rows.map((row, index) => {
                    const rowId = `${tableId}-account-${row.key}`;
                    const named = (column: string) => `${tableId}-${column} ${rowId}-name`;
                    const path = (name: string) => `lines.${index}.${name}`;
                    const result = row.kind === 'baten' || row.kind === 'lasten';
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
                            <LineCell span="half">
                                <AccountSearch
                                    name={`lines[${index}][account]`}
                                    label={n.account}
                                    labelClassName="@3xl:sr-only"
                                    labelledBy={named('account')}
                                    accounts={accounts}
                                    defaultNumber={row.account || undefined}
                                    error={error(path('account'))}
                                    onAccount={(account) =>
                                        update(row.key, {
                                            account: account?.number ?? '',
                                            kind: account?.kind,
                                            openItems: account?.openItems,
                                            relatie: account ? field(lastRelaties[account.value]) : undefined,
                                        })
                                    }
                                />
                            </LineCell>
                            {result ? (
                                <LineCell span="half">
                                    <NumberedSelect
                                        id={`${tableId}-kostenplaats-${row.key}`}
                                        name={`lines[${index}][kostenplaats]`}
                                        label={t.common.kostenplaats}
                                        labelClassName="@3xl:sr-only"
                                        labelledBy={named('kostenplaats')}
                                        items={kostenplaatsen}
                                        defaultValue={row.kostenplaats}
                                        onValue={(kostenplaats) => update(row.key, { kostenplaats })}
                                    />
                                </LineCell>
                            ) : row.openItems ? (
                                <LineCell span="half">
                                    <NumberedSelect
                                        key={row.account}
                                        id={`${tableId}-relatie-${row.key}`}
                                        name={`lines[${index}][relatie]`}
                                        label={n.relatie}
                                        labelClassName="@3xl:sr-only"
                                        items={relaties}
                                        defaultValue={row.relatie}
                                        optional
                                        placeholder={n.relatieNone}
                                        onValue={(relatie) => update(row.key, { relatie })}
                                    />
                                </LineCell>
                            ) : (
                                <span className="hidden @3xl:block" />
                            )}
                            {subkostenplaatsen && subsOf(row) ? (
                                <SubCell span="halfEnd">
                                    <SubkostenplaatsSelect
                                        key={row.kostenplaats}
                                        id={`${tableId}-subkostenplaats-${row.key}`}
                                        name={`lines[${index}][subkostenplaats]`}
                                        kostenplaats={row.kostenplaats}
                                        subkostenplaatsen={subkostenplaatsen}
                                        defaultValue={row.subkostenplaats}
                                        labelClassName="@3xl:sr-only"
                                        labelledBy={named('subkostenplaats')}
                                        onNew={() => onNewSubkostenplaats(row.kostenplaats)}
                                    />
                                </SubCell>
                            ) : (
                                withSubs && <NoSubCell />
                            )}
                            <LineCell span="halfStart">
                                <AmountInput
                                    name={`lines[${index}][debit]`}
                                    label={n.debit}
                                    labelClassName="@3xl:sr-only"
                                    labelledBy={named('debit')}
                                    required={false}
                                    defaultCents={row.debit || undefined}
                                    error={
                                        error(path('debit')) ??
                                        error(path('kostenplaats')) ??
                                        error(path('subkostenplaats')) ??
                                        error(path('rubriek')) ??
                                        error(path('rgs_mutatie')) ??
                                        error(path('relatie'))
                                    }
                                    onCents={(cents) => update(row.key, { debit: cents ?? 0 })}
                                />
                            </LineCell>
                            <LineCell span="half">
                                <AmountInput
                                    name={`lines[${index}][credit]`}
                                    label={n.credit}
                                    labelClassName="@3xl:sr-only"
                                    labelledBy={named('credit')}
                                    required={false}
                                    defaultCents={row.credit || undefined}
                                    error={error(path('credit'))}
                                    onCents={(cents) => update(row.key, { credit: cents ?? 0 })}
                                />
                            </LineCell>
                            {row.rubriek && (
                                <p className="col-span-full text-sm text-muted-foreground @3xl:col-start-2 @3xl:-col-end-2 @3xl:row-start-2">
                                    {n.rubriekOf(row.rubriek, t.rapporten.rubrieken[row.rubriek])}
                                    <input type="hidden" name={`lines[${index}][rubriek]`} value={row.rubriek} />
                                </p>
                            )}
                            {row.mutatie?.account === row.account && (
                                <input type="hidden" name={`lines[${index}][rgs_mutatie]`} value={row.mutatie.code} />
                            )}
                        </LineRow>
                    );
                })}
                <LineFooter addLine={addLine}>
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
                    {error('lines') && <p className="text-sm text-destructive">{error('lines')}</p>}
                </LineFooter>
            </fieldset>
            <BudgetNote
                budgets={budgets}
                kostenplaatsen={kostenplaatsen}
                added={rows
                    .filter((row) => row.kind === 'lasten')
                    .map((row) => ({ kostenplaats: row.kostenplaats, cents: row.debit - row.credit }))}
            />
            {reason}
            <Actions
                concept={concept?.id}
                disabled={!balanced || processing}
                correcting={reason !== undefined}
                repeat={canRepeat && !recurring && reason === undefined}
            />
        </>
    );
}

/** Adds a subkostenplaats under the line's kostenplaats; the form keeps what was filled in. */
function NewSubkostenplaats({ kostenplaats, onClose }: { kostenplaats?: Numbered; onClose: () => void }) {
    const t = useMessages();
    const form = useForm({ kostenplaats_id: kostenplaats?.value ?? '', name: '' });
    const error = form.errors.name ?? form.errors.kostenplaats_id;

    return (
        <FormDialog
            open
            onOpenChange={(open) => !open && onClose()}
            title={t.subkostenplaatsen.add}
            line={kostenplaats && `${kostenplaats.number} ${kostenplaats.name}`}
            submit={t.common.save}
            onSubmit={() =>
                form.post('/subkostenplaatsen', { preserveState: true, preserveScroll: true, onSuccess: onClose })
            }
        >
            <Field data-invalid={error ? true : undefined}>
                <FieldLabel htmlFor="new-subkostenplaats">{t.common.name}</FieldLabel>
                <Input
                    id="new-subkostenplaats"
                    value={form.data.name}
                    onChange={(event) => form.setData('name', event.target.value)}
                    maxLength={100}
                    required
                    aria-invalid={error ? true : undefined}
                />
                <FieldError>{error && validationMessage(t, error)}</FieldError>
            </Field>
        </FormDialog>
    );
}
