// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Head, Link, router, usePage } from '@inertiajs/react';
import { CircleAlertIcon } from 'lucide-react';
import { REGEXP_ONLY_DIGITS } from 'input-otp';
import { type ReactNode, useEffect, useState } from 'react';

import mark from '../../../../assets/brand/opencash-mark.svg';
import { AmountInput } from '@/components/AmountInput';
import { DatePicker } from '@/components/DatePicker';
import { useHosts } from '@/components/host-link';
import { LanguageSwitch } from '@/components/LanguageSwitch';
import { PasskeyCard } from '@/components/passkey-card';
import { Button, buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardFooter, CardHeader } from '@/components/ui/card';
import { Checkbox } from '@/components/ui/checkbox';
import {
    Field,
    FieldDescription,
    FieldError,
    FieldGroup,
    FieldLabel,
    FieldLegend,
    FieldSet,
} from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { InputOTP, InputOTPGroup, InputOTPSlot } from '@/components/ui/input-otp';
import { Progress } from '@/components/ui/progress';
import { RadioGroup, RadioGroupItem } from '@/components/ui/radio-group';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Textarea } from '@/components/ui/textarea';
import { Hint } from '@/components/hint';
import { useMessages, validationMessage } from '@/lang';
import { formatCents } from '@/money';
import { type CreationOptions, createPasskey } from '@/passkey';
import { Form, useForm } from '@/lib/form';

const TOTAL = 3;
const BOARD_ROLES = ['voorzitter', 'secretaris', 'penningmeester', 'bestuurslid'] as const;
const KINDS = ['studievereniging', 'studentenvereniging', 'sportvereniging', 'overig'] as const;
type BoardRole = (typeof BOARD_ROLES)[number];
type Kind = (typeof KINDS)[number];

/** The vereniging as the server keeps it between the steps. */
interface SignupVereniging {
    name: string;
    city: string;
    kind: Kind;
    btw_plichtig: boolean;
    boekjaar_start: string;
    role_address: string;
    about: string | null;
    link: string | null;
    /** The activeringsgrens in cents, when the applicant gave one. */
    activeringsgrens: number | null;
}

/** What the KvK source listed for the number of step 1. */
interface Found {
    number: string;
    name: string | null;
    city: string | null;
}

type Props = { step: 1 | 2 | 3 } & (
    | { page: 'kvk'; kvk: string | null }
    | { page: 'inUse' }
    | { page: 'vereniging'; found: Found | null; vereniging: SignupVereniging | null }
    | {
          page: 'account';
          account: { name: string; email: string; board_role: BoardRole } | null;
          /** Whether the applicant accepts the verwerkersovereenkomst and the gebruiksvoorwaarden here. */
          accepting: boolean;
      }
    | { page: 'code'; email: string; code: { attemptsLeft: number; expired: boolean; resendIn: number } }
    | { page: 'passkey'; options: CreationOptions }
);

/** Walks a new vereniging through the signup wizard of docs/ARCHITECTURE.md 4.3, one page per URL. */
export default function Signup(props: Props) {
    const t = useMessages();
    const s = t.signup;
    const progress = s.step(props.step, TOTAL);
    // The browser's back and forward buttons restore a page as it was first shown; the session holds
    // what was filled in since, so a step reached through the history asks the server again.
    useEffect(
        () =>
            router.on('navigate', (event) => {
                if (event.detail.type === 'history') {
                    router.visit(event.detail.page.url, { replace: true, preserveState: false, preserveScroll: true });
                }
            }),
        [],
    );

    return (
        <>
            <Head title={s.title} />
            <div className="grid min-h-svh bg-muted lg:grid-cols-[minmax(0,5fr)_minmax(0,7fr)]">
                <Aside />
                <main className="flex flex-col items-center justify-center gap-6 p-6 md:p-10">
                    <p className="flex items-center gap-2 self-center text-lg font-extrabold tracking-tight lg:hidden">
                        <img src={mark} alt="" className="size-8" />
                        OpenCash
                    </p>
                    <div className="flex w-full max-w-md flex-col gap-6">
                        {props.page === 'passkey' ? (
                            <PasskeyCard
                                title={s.steps.passkey}
                                description={s.passkeyLine}
                                button={t.enrol.button}
                                cancelled={t.enrol.cancelled}
                                action="/aanmelden/passkey"
                                ceremony={() => createPasskey(props.options)}
                                onError={() => router.reload({ only: ['options'] })}
                            />
                        ) : (
                            <Card>
                                <CardHeader>
                                    <CardDescription>{progress}</CardDescription>
                                    <h1 className="text-xl font-semibold">{s.steps[props.page]}</h1>
                                    <Progress value={(props.step / TOTAL) * 100} aria-label={progress} />
                                </CardHeader>
                                {props.page === 'kvk' && <KvkStep kvk={props.kvk} />}
                                {props.page === 'inUse' && <InUseStep />}
                                {props.page === 'vereniging' && (
                                    <VerenigingStep found={props.found} vereniging={props.vereniging} />
                                )}
                                {props.page === 'account' && (
                                    <AccountStep account={props.account} accepting={props.accepting} />
                                )}
                                {props.page === 'code' && <CodeStep email={props.email} code={props.code} />}
                            </Card>
                        )}
                        {props.page === 'kvk' && (
                            <p className="self-center text-sm text-muted-foreground">
                                {s.already}{' '}
                                <Link href="/sign-in" className="text-foreground underline underline-offset-4">
                                    {s.signIn}
                                </Link>
                            </p>
                        )}
                        <div className="self-center">
                            <LanguageSwitch />
                        </div>
                    </div>
                </main>
            </div>
        </>
    );
}

/** The side panel: the brand, the promise and the motto. */
function Aside() {
    const s = useMessages().signup;

    return (
        <aside className="hidden flex-col justify-between gap-10 bg-primary p-10 text-primary-foreground lg:flex">
            <p className="flex items-center gap-2 text-lg font-extrabold tracking-tight">
                <img src={mark} alt="" className="size-8 rounded-full bg-background p-1" />
                OpenCash
            </p>
            <div className="flex max-w-md flex-col gap-4">
                <p className="text-4xl font-extrabold tracking-tight">{s.free}</p>
                <ul className="flex flex-col gap-2 text-lg">
                    {s.points.map((point) => (
                        <li key={point}>{point}</li>
                    ))}
                </ul>
            </div>
            <p className="text-lg font-semibold">{s.motto}</p>
        </aside>
    );
}

/** The footer of a step: back to the page before, and the submit button. */
function Footer({ back, processing }: { back?: string; processing: boolean }) {
    const s = useMessages().signup;

    return (
        <CardFooter className="justify-between gap-2">
            {back ? (
                <Link href={back} className={buttonVariants({ variant: 'ghost' })}>
                    {s.back}
                </Link>
            ) : (
                <span />
            )}
            <Button type="submit" disabled={processing}>
                {s.next}
            </Button>
        </CardFooter>
    );
}

/** A field with its label and the server's message. */
function TextField({
    id,
    label,
    error,
    children,
}: {
    id: string;
    label: ReactNode;
    error: string | undefined;
    children: ReactNode;
}) {
    const t = useMessages();

    return (
        <Field data-invalid={error ? true : undefined}>
            <FieldLabel htmlFor={id}>{label}</FieldLabel>
            {children}
            <FieldError id={`${id}-error`}>{error && validationMessage(t, error)}</FieldError>
        </Field>
    );
}

/** Step 1: the vereniging found by its KvK number, or on without one. */
function KvkStep({ kvk }: { kvk: string | null }) {
    const s = useMessages().signup;

    return (
        <CardContent className="flex flex-col gap-6">
            <Form action="/aanmelden" method="post" className="flex flex-col gap-3">
                {({ errors, processing }) => (
                    <>
                        <TextField id="kvk" label={s.kvk} error={errors.kvk}>
                            <div className="flex gap-2">
                                <Input
                                    id="kvk"
                                    name="kvk"
                                    inputMode="numeric"
                                    pattern="[0-9]{8}"
                                    maxLength={8}
                                    required
                                    autoComplete="off"
                                    className="tabular-nums"
                                    defaultValue={kvk ?? undefined}
                                    aria-invalid={errors.kvk ? true : undefined}
                                    aria-describedby={errors.kvk ? 'kvk-error' : undefined}
                                />
                                <Button type="submit" disabled={processing}>
                                    {s.lookup}
                                </Button>
                            </div>
                        </TextField>
                    </>
                )}
            </Form>
            <Form action="/aanmelden/zonder-kvk" method="post" className="flex items-center gap-1">
                {({ processing }) => (
                    <>
                        <Button type="submit" variant="link" className="px-0" disabled={processing}>
                            {s.withoutKvk}
                        </Button>
                        <Hint text={s.noKvkWhy} />
                    </>
                )}
            </Form>
        </CardContent>
    );
}

/** The page for a KvK number that has an administration in OpenCash already. */
function InUseStep() {
    const t = useMessages();
    const s = t.signup;

    return (
        <>
            <CardContent>
                <p>{s.inUseLine}</p>
                <p className="mt-4 text-muted-foreground">
                    {s.inUseNewBestuur}{' '}
                    <Link href="/overname" className="text-primary underline underline-offset-4">
                        {t.takeover.title}
                    </Link>
                </p>
            </CardContent>
            <CardFooter className="justify-between gap-2">
                <Link href="/aanmelden" className={buttonVariants({ variant: 'ghost' })}>
                    {s.back}
                </Link>
                <Link href="/sign-in" className={buttonVariants()}>
                    {s.signIn}
                </Link>
            </CardFooter>
        </>
    );
}

/** Step 2: the vereniging's name, kind, place, boekjaar, btw and role address. */
function VerenigingStep({ found, vereniging }: { found: Found | null; vereniging: SignupVereniging | null }) {
    const t = useMessages();
    const s = t.signup;
    const { locale } = usePage().props;
    const kinds = KINDS.map((kind) => ({ value: kind, label: s.kinds[kind] }));
    const [kind, setKind] = useState<Kind | null>(vereniging?.kind ?? null);
    const [btw, setBtw] = useState<string>(vereniging === null ? '' : String(vereniging.btw_plichtig));

    return (
        <Form
            action="/aanmelden/vereniging"
            method="post"
            transform={(data) => ({ ...data, kind, btw_plichtig: btw === '' ? undefined : btw === 'true' })}
            className="flex flex-col gap-6"
        >
            {({ errors, processing }) => (
                <>
                    <CardContent>
                        <FieldGroup>
                            {found && (
                                <div className="flex items-start justify-between gap-3 rounded-lg border bg-background p-3 text-sm">
                                    <div className="flex flex-col">
                                        <span className="font-medium">{found.name ?? s.kvk}</span>
                                        <span className="text-muted-foreground tabular-nums">
                                            {[`KvK ${found.number}`, found.city].filter(Boolean).join(' · ')}
                                        </span>
                                    </div>
                                    <Link href="/aanmelden" className="shrink-0 underline underline-offset-4">
                                        {s.otherNumber}
                                    </Link>
                                </div>
                            )}
                            <TextField id="name" label={s.name} error={errors.name}>
                                <Input
                                    id="name"
                                    name="name"
                                    required
                                    maxLength={200}
                                    autoComplete="organization"
                                    defaultValue={vereniging?.name ?? found?.name ?? undefined}
                                    aria-invalid={errors.name ? true : undefined}
                                />
                            </TextField>
                            <TextField id="kind" label={s.kind} error={errors.kind}>
                                <Select
                                    name="kind"
                                    items={kinds}
                                    value={kind}
                                    onValueChange={(value) => value && setKind(value as Kind)}
                                >
                                    <SelectTrigger
                                        id="kind"
                                        className="w-full"
                                        aria-invalid={errors.kind ? true : undefined}
                                    >
                                        <SelectValue />
                                    </SelectTrigger>
                                    <SelectContent>
                                        {kinds.map((option) => (
                                            <SelectItem key={option.value} value={option.value}>
                                                {option.label}
                                            </SelectItem>
                                        ))}
                                    </SelectContent>
                                </Select>
                            </TextField>
                            <TextField id="city" label={s.city} error={errors.city}>
                                <Input
                                    id="city"
                                    name="city"
                                    required
                                    maxLength={100}
                                    autoComplete="address-level2"
                                    defaultValue={vereniging?.city ?? found?.city ?? undefined}
                                    aria-invalid={errors.city ? true : undefined}
                                />
                            </TextField>
                            {found === null && (
                                <>
                                    <TextField id="about" label={s.about} error={errors.about}>
                                        <Textarea
                                            id="about"
                                            name="about"
                                            required
                                            maxLength={500}
                                            defaultValue={vereniging?.about ?? undefined}
                                            aria-invalid={errors.about ? true : undefined}
                                        />
                                    </TextField>
                                    <TextField id="link" label={s.link} error={errors.link}>
                                        <Input
                                            id="link"
                                            name="link"
                                            type="url"
                                            required
                                            maxLength={500}
                                            placeholder="https://"
                                            defaultValue={vereniging?.link ?? undefined}
                                            aria-invalid={errors.link ? true : undefined}
                                        />
                                    </TextField>
                                </>
                            )}
                            <DatePicker
                                name="year_start"
                                label={s.yearStart}
                                defaultValue={vereniging?.boekjaar_start}
                                error={errors.year_start && validationMessage(t, errors.year_start)}
                            />
                            <FieldDescription className="-mt-4">{s.yearStartHint}</FieldDescription>
                            <FieldSet data-invalid={errors.btw_plichtig ? true : undefined}>
                                <FieldLegend variant="label" className="flex items-center gap-1">
                                    {s.btw}
                                    <Hint text={s.btwHint} />
                                </FieldLegend>
                                <RadioGroup value={btw} onValueChange={(value) => setBtw(String(value))}>
                                    {(['true', 'false'] as const).map((value) => (
                                        <Field key={value} orientation="horizontal">
                                            <RadioGroupItem
                                                value={value}
                                                id={`btw-${value}`}
                                                aria-invalid={errors.btw_plichtig ? true : undefined}
                                            />
                                            <FieldLabel htmlFor={`btw-${value}`} className="font-normal">
                                                {value === 'true' ? s.yes : s.no}
                                            </FieldLabel>
                                        </Field>
                                    ))}
                                </RadioGroup>
                                <FieldError>
                                    {errors.btw_plichtig && validationMessage(t, errors.btw_plichtig)}
                                </FieldError>
                            </FieldSet>
                            <AmountInput
                                name="activeringsgrens"
                                label={
                                    <span className="flex items-center gap-1">
                                        {s.threshold}
                                        <Hint text={s.thresholdHint} />
                                    </span>
                                }
                                placeholder={formatCents(45000, locale)}
                                defaultCents={vereniging?.activeringsgrens ?? undefined}
                                required={false}
                                error={errors.activeringsgrens && validationMessage(t, errors.activeringsgrens)}
                            />
                            <TextField
                                id="address"
                                label={
                                    <span className="flex items-center gap-1">
                                        {s.address}
                                        <Hint text={s.addressHint} />
                                    </span>
                                }
                                error={errors.role_address}
                            >
                                <Input
                                    id="address"
                                    name="role_address"
                                    type="email"
                                    placeholder="bestuur@"
                                    required
                                    maxLength={254}
                                    defaultValue={vereniging?.role_address}
                                    aria-invalid={errors.role_address ? true : undefined}
                                />
                            </TextField>
                        </FieldGroup>
                    </CardContent>
                    <Footer back="/aanmelden" processing={processing} />
                </>
            )}
        </Form>
    );
}

/** Step 3: the applicant's name, address and place in the bestuur, under the privacy line. */
function AccountStep({
    account,
    accepting,
}: {
    account: { name: string; email: string; board_role: BoardRole } | null;
    accepting: boolean;
}) {
    const t = useMessages();
    const s = t.signup;
    const roles = BOARD_ROLES.map((role) => ({ value: role, label: s.roles[role] }));
    const [role, setRole] = useState<BoardRole | null>(account?.board_role ?? null);
    const [accepted, setAccepted] = useState(false);
    const hosts = useHosts();
    const link = (href: string, label: string) => (
        <a href={href} target="_blank" rel="noopener" className="text-foreground underline underline-offset-4">
            {label}
        </a>
    );

    return (
        <Form
            action="/aanmelden/account"
            method="post"
            transform={(data) => ({ ...data, board_role: role, accepted })}
            className="flex flex-col gap-6"
        >
            {({ errors, processing }) => (
                <>
                    <CardContent className="flex flex-col gap-6">
                        <FieldGroup>
                            <TextField id="own-name" label={t.common.name} error={errors.name}>
                                <Input
                                    id="own-name"
                                    name="name"
                                    required
                                    maxLength={200}
                                    autoComplete="name"
                                    defaultValue={account?.name}
                                    aria-invalid={errors.name ? true : undefined}
                                />
                            </TextField>
                            <TextField id="own-email" label={t.common.email} error={errors.email}>
                                <Input
                                    id="own-email"
                                    name="email"
                                    type="email"
                                    required
                                    maxLength={254}
                                    autoComplete="email"
                                    defaultValue={account?.email}
                                    aria-invalid={errors.email ? true : undefined}
                                />
                            </TextField>
                            <TextField id="role" label={s.role} error={errors.board_role}>
                                <Select
                                    name="board_role"
                                    items={roles}
                                    value={role}
                                    onValueChange={(value) => value && setRole(value as BoardRole)}
                                >
                                    <SelectTrigger
                                        id="role"
                                        className="w-full"
                                        aria-invalid={errors.board_role ? true : undefined}
                                    >
                                        <SelectValue />
                                    </SelectTrigger>
                                    <SelectContent>
                                        {roles.map((option) => (
                                            <SelectItem key={option.value} value={option.value}>
                                                {option.label}
                                            </SelectItem>
                                        ))}
                                    </SelectContent>
                                </Select>
                            </TextField>
                            {accepting && (
                                <Field
                                    orientation="horizontal"
                                    className="items-start"
                                    data-invalid={errors.accepted ? true : undefined}
                                >
                                    <Checkbox
                                        id="accepted"
                                        name="accepted"
                                        className="mt-0.5"
                                        checked={accepted}
                                        onCheckedChange={(checked) => setAccepted(checked === true)}
                                        aria-invalid={errors.accepted ? true : undefined}
                                        aria-describedby={errors.accepted ? 'accepted-error' : undefined}
                                    />
                                    <div className="flex flex-col gap-1">
                                        <FieldLabel htmlFor="accepted" className="font-normal">
                                            {s.accept}
                                        </FieldLabel>
                                        <FieldDescription>
                                            {link(`${hosts.site}/juridisch/verwerkersovereenkomst`, s.agreement)} ·{' '}
                                            {link(`${hosts.site}/juridisch/gebruiksvoorwaarden`, s.terms)}
                                        </FieldDescription>
                                        <FieldError id="accepted-error">
                                            {errors.accepted && validationMessage(t, errors.accepted)}
                                        </FieldError>
                                    </div>
                                </Field>
                            )}
                        </FieldGroup>
                        <p className="text-sm text-muted-foreground">
                            {s.privacy}{' '}
                            <a
                                href={`${hosts.site}/juridisch/privacyverklaring`}
                                className="text-foreground underline underline-offset-4"
                            >
                                {s.privacyMore}
                            </a>
                            {!accepting && (
                                <>
                                    {' · '}
                                    {link(`${hosts.site}/juridisch/gebruiksvoorwaarden`, s.terms)}
                                </>
                            )}
                        </p>
                        <p className="text-sm text-muted-foreground">
                            {s.objection}{' '}
                            <a
                                href="mailto:privacy@opencash.nl"
                                className="text-foreground underline underline-offset-4"
                            >
                                privacy@opencash.nl
                            </a>
                        </p>
                    </CardContent>
                    <Footer back="/aanmelden/vereniging" processing={processing} />
                </>
            )}
        </Form>
    );
}

/** Step 3 continued: the six-digit code from the confirmation e-mail, with a countdown before a new code. */
function CodeStep({
    email,
    code,
}: {
    email: string;
    code: { attemptsLeft: number; expired: boolean; resendIn: number };
}) {
    const t = useMessages();
    const s = t.signup;
    const form = useForm({ code: '' });
    const [wait, setWait] = useState(code.resendIn);
    useEffect(() => setWait(code.resendIn), [code.resendIn]);
    useEffect(() => {
        if (wait <= 0) return;
        const timer = setTimeout(() => setWait(wait - 1), 1000);
        return () => clearTimeout(timer);
    }, [wait]);
    const key = form.errors.code ?? (code.expired ? 'signupCodeExpired' : undefined);
    const error = key && validationMessage(t, key);
    const blocked = code.attemptsLeft === 0 || code.expired;

    return (
        <form
            onSubmit={(event) => {
                event.preventDefault();
                form.post('/aanmelden/code', { onError: () => form.reset('code') });
            }}
            className="flex flex-col gap-6"
        >
            <CardContent>
                <FieldGroup>
                    <Field data-invalid={error ? true : undefined}>
                        <FieldLabel htmlFor="code">{s.codeLabel}</FieldLabel>
                        <FieldDescription id="code-line">{s.codeLine(email)}</FieldDescription>
                        <InputOTP
                            id="code"
                            maxLength={6}
                            pattern={REGEXP_ONLY_DIGITS}
                            inputMode="numeric"
                            autoComplete="one-time-code"
                            value={form.data.code}
                            onChange={(value) => form.setData('code', value)}
                            disabled={blocked}
                            aria-invalid={error ? true : undefined}
                            aria-describedby={error ? 'code-line code-error' : 'code-line'}
                        >
                            <InputOTPGroup>
                                {[0, 1, 2, 3, 4, 5].map((index) => (
                                    <InputOTPSlot
                                        key={index}
                                        index={index}
                                        aria-invalid={error ? true : undefined}
                                        className="size-11 text-lg"
                                    />
                                ))}
                            </InputOTPGroup>
                        </InputOTP>
                        {error && (
                            <FieldError id="code-error" className="flex items-center gap-2">
                                <CircleAlertIcon className="size-4 shrink-0" />
                                {error}
                            </FieldError>
                        )}
                    </Field>
                    <div className="flex flex-wrap items-center gap-3">
                        <Button
                            type="button"
                            variant="outline"
                            disabled={wait > 0}
                            onClick={() => router.put('/aanmelden/code', {}, { onSuccess: () => form.reset() })}
                        >
                            {s.resend}
                        </Button>
                        {wait > 0 && (
                            <span className="text-sm text-muted-foreground tabular-nums">{s.resendIn(wait)}</span>
                        )}
                    </div>
                </FieldGroup>
            </CardContent>
            <Footer back="/aanmelden/account" processing={form.processing || blocked} />
        </form>
    );
}
