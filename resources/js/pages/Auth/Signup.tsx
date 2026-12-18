// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Form, Head, Link, router, useForm } from '@inertiajs/react';
import { CircleAlertIcon } from 'lucide-react';
import { REGEXP_ONLY_DIGITS } from 'input-otp';
import { type ReactNode, useEffect, useState } from 'react';

import mark from '../../../../assets/brand/opencash-mark.svg';
import { DatePicker } from '@/components/DatePicker';
import { LanguageSwitch } from '@/components/LanguageSwitch';
import { PasskeyCard } from '@/components/passkey-card';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardFooter, CardHeader } from '@/components/ui/card';
import { Checkbox } from '@/components/ui/checkbox';
import { Field, FieldDescription, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { InputOTP, InputOTPGroup, InputOTPSlot } from '@/components/ui/input-otp';
import { Progress } from '@/components/ui/progress';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Textarea } from '@/components/ui/textarea';
import { useMessages, validationMessage } from '@/lang';
import type { Messages } from '@/lang/nl';
import { type CreationOptions, createPasskey } from '@/passkey';

const TOTAL = 5;
const BOARD_ROLES = ['voorzitter', 'secretaris', 'penningmeester', 'bestuurslid'] as const;
type BoardRole = (typeof BOARD_ROLES)[number];

/** The vereniging a signup names, as the server keeps it between the steps. */
interface SignupVereniging {
    name: string;
    kvk_number: string | null;
    about: string | null;
    link: string | null;
    city: string;
    board_role: BoardRole;
}

type Props =
    | { step: 1; applicant: { name: string; email: string } | null }
    | { step: 2; email: string; code: { attemptsLeft: number; expired: boolean; resendIn: number } }
    | { step: 3; vereniging: SignupVereniging | null }
    | { step: 4; year: { start: string; role_address: string } | null }
    | { step: 5; options: CreationOptions };

const back = ['/aanmelden', '/aanmelden/code', '/aanmelden/vereniging', '/aanmelden/boekjaar'];

/** Walks a new vereniging through the signup of docs/ARCHITECTURE.md 4.3, one step per page. */
export default function Signup(props: Props) {
    const t = useMessages();
    const s = t.signup;
    const titles = [s.steps.email, s.steps.code, s.steps.vereniging, s.steps.boekjaar, s.steps.passkey];

    return (
        <>
            <Head title={s.title} />
            <main className="flex min-h-svh flex-col items-center justify-center gap-6 bg-muted p-6 md:p-10">
                <div className="flex w-full max-w-md flex-col gap-6">
                    <p className="flex items-center gap-2 self-center text-lg font-extrabold tracking-tight">
                        <img src={mark} alt="" className="size-8" />
                        OpenCash
                    </p>
                    {props.step === 5 ? (
                        <PasskeyCard
                            title={titles[4]}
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
                                <CardDescription>{s.step(props.step, TOTAL)}</CardDescription>
                                <h1 className="text-xl font-semibold">{titles[props.step - 1]}</h1>
                                <Progress value={(props.step / TOTAL) * 100} aria-label={s.step(props.step, TOTAL)} />
                            </CardHeader>
                            {props.step === 1 && <ApplicantStep applicant={props.applicant} />}
                            {props.step === 2 && <CodeStep email={props.email} code={props.code} />}
                            {props.step === 3 && <VerenigingStep vereniging={props.vereniging} />}
                            {props.step === 4 && <YearStep year={props.year} />}
                        </Card>
                    )}
                    {props.step === 1 && (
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
        </>
    );
}

/** The footer of a step: back to the step before, and the submit button. */
function Footer({ step, processing }: { step: number; processing: boolean }) {
    const s = useMessages().signup;

    return (
        <CardFooter className="justify-between gap-2">
            {step > 1 ? (
                <Button variant="ghost" nativeButton={false} render={<Link href={back[step - 2]} />}>
                    {s.back}
                </Button>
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
    label: string;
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

/** Asks the applicant's name and address, under the short privacy notice (AVG art. 13). */
function ApplicantStep({ applicant }: { applicant: { name: string; email: string } | null }) {
    const t = useMessages();
    const s = t.signup;

    return (
        <Form action="/aanmelden" method="post" className="flex flex-col gap-6">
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
                                    defaultValue={applicant?.name}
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
                                    defaultValue={applicant?.email}
                                    aria-invalid={errors.email ? true : undefined}
                                />
                            </TextField>
                        </FieldGroup>
                        <div className="flex flex-col gap-2 text-sm text-muted-foreground">
                            {s.privacy.map((line) => (
                                <p key={line}>{line}</p>
                            ))}
                            <a
                                href="/juridisch/privacyverklaring"
                                className="self-start text-foreground underline underline-offset-4"
                            >
                                {s.privacyMore}
                            </a>
                        </div>
                    </CardContent>
                    <Footer step={1} processing={processing} />
                </>
            )}
        </Form>
    );
}

/** Asks for the six-digit code from the confirmation e-mail, with a countdown before a new code. */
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
            <Footer step={2} processing={form.processing || blocked} />
        </form>
    );
}

/** Asks for the vereniging: its name, its KvK number or a description and a link, its city, and the applicant's role. */
function VerenigingStep({ vereniging }: { vereniging: SignupVereniging | null }) {
    const t = useMessages();
    const s = t.signup;
    const form = useForm({
        name: vereniging?.name ?? '',
        no_kvk: vereniging !== null && vereniging.kvk_number === null,
        kvk: vereniging?.kvk_number ?? '',
        about: vereniging?.about ?? '',
        link: vereniging?.link ?? '',
        city: vereniging?.city ?? '',
        board_role: vereniging?.board_role ?? '',
    });
    const errors = form.errors as Partial<Record<keyof typeof form.data, string>>;
    const roles = BOARD_ROLES.map((role) => ({ value: role, label: s.roles[role] }));
    const invalid = (field: keyof typeof form.data) => (errors[field] ? true : undefined);

    return (
        <form
            onSubmit={(event) => {
                event.preventDefault();
                form.transform((data) => ({
                    ...data,
                    kvk: data.no_kvk ? null : data.kvk,
                    about: data.no_kvk ? data.about : null,
                    link: data.no_kvk ? data.link : null,
                }));
                form.post('/aanmelden/vereniging');
            }}
            className="flex flex-col gap-6"
        >
            <CardContent>
                <FieldGroup>
                    <TextField id="name" label={s.name} error={errors.name}>
                        <Input
                            id="name"
                            required
                            maxLength={200}
                            autoComplete="organization"
                            value={form.data.name}
                            onChange={(event) => form.setData('name', event.target.value)}
                            aria-invalid={invalid('name')}
                        />
                    </TextField>
                    {form.data.no_kvk ? (
                        <>
                            <TextField id="about" label={s.about} error={errors.about}>
                                <Textarea
                                    id="about"
                                    required
                                    maxLength={500}
                                    value={form.data.about}
                                    onChange={(event) => form.setData('about', event.target.value)}
                                    aria-invalid={invalid('about')}
                                />
                            </TextField>
                            <TextField id="link" label={s.link} error={errors.link}>
                                <Input
                                    id="link"
                                    type="url"
                                    required
                                    maxLength={500}
                                    placeholder="https://"
                                    value={form.data.link}
                                    onChange={(event) => form.setData('link', event.target.value)}
                                    aria-invalid={invalid('link')}
                                />
                            </TextField>
                        </>
                    ) : (
                        <TextField id="kvk" label={s.kvk} error={errors.kvk}>
                            <Input
                                id="kvk"
                                inputMode="numeric"
                                pattern="[0-9]{8}"
                                maxLength={8}
                                required
                                className="tabular-nums"
                                value={form.data.kvk}
                                onChange={(event) => form.setData('kvk', event.target.value)}
                                aria-invalid={invalid('kvk')}
                            />
                        </TextField>
                    )}
                    <Field orientation="horizontal">
                        <Checkbox
                            id="no-kvk"
                            checked={form.data.no_kvk}
                            onCheckedChange={(checked) => form.setData('no_kvk', checked === true)}
                            aria-describedby="no-kvk-why"
                        />
                        <div className="flex flex-col gap-1">
                            <FieldLabel htmlFor="no-kvk" className="font-normal">
                                {s.noKvk}
                            </FieldLabel>
                            <FieldDescription id="no-kvk-why">{s.noKvkWhy}</FieldDescription>
                        </div>
                    </Field>
                    <TextField id="city" label={s.city} error={errors.city}>
                        <Input
                            id="city"
                            required
                            maxLength={100}
                            autoComplete="address-level2"
                            value={form.data.city}
                            onChange={(event) => form.setData('city', event.target.value)}
                            aria-invalid={invalid('city')}
                        />
                    </TextField>
                    <TextField id="role" label={s.role} error={errors.board_role}>
                        <Select
                            items={roles}
                            value={form.data.board_role === '' ? null : form.data.board_role}
                            onValueChange={(value) => value && form.setData('board_role', value as BoardRole)}
                        >
                            <SelectTrigger id="role" className="w-full" aria-invalid={invalid('board_role')}>
                                <SelectValue />
                            </SelectTrigger>
                            <SelectContent>
                                {roles.map((role) => (
                                    <SelectItem key={role.value} value={role.value}>
                                        {role.label}
                                    </SelectItem>
                                ))}
                            </SelectContent>
                        </Select>
                    </TextField>
                </FieldGroup>
            </CardContent>
            <Footer step={3} processing={form.processing} />
        </form>
    );
}

/** Asks the first day of the boekjaar and the address of the bestuur. */
function YearStep({ year }: { year: { start: string; role_address: string } | null }) {
    const t = useMessages();
    const s: Messages['signup'] = t.signup;

    return (
        <Form action="/aanmelden/boekjaar" method="post" className="flex flex-col gap-6">
            {({ errors, processing }) => (
                <>
                    <CardContent>
                        <FieldGroup>
                            <DatePicker
                                name="year_start"
                                label={s.yearStart}
                                defaultValue={year?.start}
                                error={errors.year_start && validationMessage(t, errors.year_start)}
                            />
                            <FieldDescription className="-mt-4">{s.yearStartHint}</FieldDescription>
                            <TextField id="address" label={s.address} error={errors.role_address}>
                                <Input
                                    id="address"
                                    name="role_address"
                                    type="email"
                                    placeholder="bestuur@"
                                    required
                                    maxLength={254}
                                    defaultValue={year?.role_address}
                                    aria-invalid={errors.role_address ? true : undefined}
                                />
                            </TextField>
                        </FieldGroup>
                    </CardContent>
                    <Footer step={4} processing={processing} />
                </>
            )}
        </Form>
    );
}
