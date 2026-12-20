// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, router } from '@inertiajs/react';
import { CircleCheckIcon, UploadIcon } from 'lucide-react';
import { REGEXP_ONLY_DIGITS } from 'input-otp';
import { type DragEvent, type ReactNode, useEffect, useState } from 'react';

import { AuthFrame } from '@/components/auth-frame';
import { useHosts } from '@/components/host-link';
import { Button, buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardFooter, CardHeader } from '@/components/ui/card';
import { Field, FieldDescription, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { InputOTP, InputOTPGroup, InputOTPSlot } from '@/components/ui/input-otp';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Spinner } from '@/components/ui/spinner';
import { useMessages, validationMessage } from '@/lang';
import type { Messages } from '@/lang/nl';
import { Form, useForm } from '@/lib/form';

type BoardRole = keyof Messages['signup']['roles'];
type Outcome = keyof Messages['kvkUittreksel']['outcomes'];

type Props =
    | { page: 'applicant'; applicant: { kvk: string; name: string; email: string; board_role: BoardRole } | null }
    | { page: 'code'; email: string; code: { attemptsLeft: number; expired: boolean; resendIn: number } }
    | { page: 'extract'; name: string }
    | { page: 'sent' };

/**
 * Lets a new bestuur that reaches no current role holder request the administration: the
 * applicant, the code that confirms the address, and the signed KvK extract naming them as
 * bestuurder. The role holders get 14 days to object; the OpenCash team then sends the invitation.
 */
export default function Takeover(props: Props) {
    const o = useMessages().takeover;

    return (
        <AuthFrame title={o.title}>
            <Card>
                <CardHeader>
                    <h1 className="text-xl font-semibold">{o.steps[props.page]}</h1>
                    {props.page === 'applicant' && <CardDescription>{o.line}</CardDescription>}
                </CardHeader>
                {props.page === 'applicant' && <ApplicantStep applicant={props.applicant} />}
                {props.page === 'code' && <CodeStep email={props.email} code={props.code} />}
                {props.page === 'extract' && <ExtractStep />}
                {props.page === 'sent' && (
                    <CardContent className="flex gap-3">
                        <CircleCheckIcon aria-hidden className="mt-0.5 size-5 shrink-0 text-primary" />
                        <p>{o.sentLine}</p>
                    </CardContent>
                )}
            </Card>
        </AuthFrame>
    );
}

/** A field with its label and the server's message. */
function TextField({ id, label, error, children }: { id: string; label: string; error?: string; children: ReactNode }) {
    const t = useMessages();

    return (
        <Field data-invalid={error ? true : undefined}>
            <FieldLabel htmlFor={id}>{label}</FieldLabel>
            {children}
            <FieldError id={`${id}-error`}>{error && validationMessage(t, error)}</FieldError>
        </Field>
    );
}

/** The footer of a step: back, and the submit button. */
function Footer({ back, label, processing }: { back: string; label?: string; processing: boolean }) {
    const s = useMessages().signup;

    return (
        <CardFooter className="justify-between gap-2">
            <Link href={back} className={buttonVariants({ variant: 'ghost' })}>
                {s.back}
            </Link>
            <Button type="submit" disabled={processing}>
                {processing && <Spinner data-icon="inline-start" />}
                {label ?? s.next}
            </Button>
        </CardFooter>
    );
}

/** The vereniging's KvK number, and the applicant's name, address and place in the bestuur. */
function ApplicantStep({ applicant }: { applicant: Extract<Props, { page: 'applicant' }>['applicant'] }) {
    const t = useMessages();
    const hosts = useHosts();
    const s = t.signup;
    const roles = (Object.keys(s.roles) as BoardRole[]).map((role) => ({ value: role, label: s.roles[role] }));
    const [role, setRole] = useState<BoardRole | null>(applicant?.board_role ?? null);

    return (
        <Form
            action="/overname"
            method="post"
            transform={(data) => ({ ...data, board_role: role })}
            className="flex flex-col gap-6"
        >
            {({ errors, processing }) => (
                <>
                    <CardContent>
                        <FieldGroup>
                            <TextField id="kvk" label={s.kvk} error={errors.kvk}>
                                <Input
                                    id="kvk"
                                    name="kvk"
                                    inputMode="numeric"
                                    pattern="[0-9]{8}"
                                    maxLength={8}
                                    required
                                    autoComplete="off"
                                    className="tabular-nums"
                                    defaultValue={applicant?.kvk}
                                    aria-invalid={errors.kvk ? true : undefined}
                                    aria-describedby={errors.kvk ? 'kvk-error' : undefined}
                                />
                            </TextField>
                            <TextField id="own-name" label={t.common.name} error={errors.name}>
                                <Input
                                    id="own-name"
                                    name="name"
                                    required
                                    maxLength={200}
                                    autoComplete="name"
                                    defaultValue={applicant?.name}
                                    aria-invalid={errors.name ? true : undefined}
                                    aria-describedby={errors.name ? 'own-name-error' : undefined}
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
                                    aria-describedby={errors.email ? 'own-email-error' : undefined}
                                />
                            </TextField>
                            <TextField id="role" label={s.role} error={errors.board_role}>
                                <Select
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
                        </FieldGroup>
                        <p className="mt-6 text-sm text-muted-foreground">
                            {s.privacy}{' '}
                            <a
                                href={`${hosts.site}/juridisch/privacyverklaring`}
                                className="text-foreground underline underline-offset-4"
                            >
                                {s.privacyMore}
                            </a>
                        </p>
                        <p className="mt-2 text-sm text-muted-foreground">
                            {s.objection}{' '}
                            <a
                                href="mailto:privacy@opencash.nl"
                                className="text-foreground underline underline-offset-4"
                            >
                                privacy@opencash.nl
                            </a>
                        </p>
                    </CardContent>
                    <Footer back="/aanmelden" processing={processing} />
                </>
            )}
        </Form>
    );
}

/** The six-digit code from the e-mail, with a countdown before a new code. */
function CodeStep({ email, code }: Omit<Extract<Props, { page: 'code' }>, 'page'>) {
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
                form.post('/overname/code', { onError: () => form.reset('code') });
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
                        <FieldError id="code-error">{error}</FieldError>
                    </Field>
                    <div className="flex flex-wrap items-center gap-3">
                        <Button
                            type="button"
                            variant="outline"
                            disabled={wait > 0}
                            onClick={() => router.put('/overname/code', {}, { onSuccess: () => form.reset() })}
                        >
                            {s.resend}
                        </Button>
                        {wait > 0 && (
                            <span className="text-sm text-muted-foreground tabular-nums">{s.resendIn(wait)}</span>
                        )}
                    </div>
                </FieldGroup>
            </CardContent>
            <Footer back="/overname" processing={form.processing || blocked} />
        </form>
    );
}

/** The signed KvK extract that names the applicant as bestuurder; it files the request. */
function ExtractStep() {
    const t = useMessages();
    const o = t.takeover;
    const k = t.kvkUittreksel;
    const [name, setName] = useState<string>();
    const form = useForm<{ file: File | null }>({ file: null });
    const pick = (files: FileList | null) => {
        const file = files?.[0] ?? null;
        form.setData('file', file);
        setName(file?.name);
    };
    const onDrop = (event: DragEvent<HTMLLabelElement>) => {
        event.preventDefault();
        pick(event.dataTransfer.files);
    };
    const message = (key: string) => {
        if (!key.startsWith('takeoverExtract|')) return validationMessage(t, key);
        const outcome = key.slice('takeoverExtract|'.length) as Outcome;
        return outcome === 'other_legal_form' || outcome === 'unknown_legal_form'
            ? o.notVereniging
            : k.outcomes[outcome];
    };
    const error = form.errors.file && message(form.errors.file);

    return (
        <form
            onSubmit={(event) => {
                event.preventDefault();
                form.post('/overname/uittreksel');
            }}
            className="flex flex-col gap-6"
        >
            <CardContent>
                <Field data-invalid={error ? true : undefined}>
                    <FieldDescription id="extract-line">{o.extractLine}</FieldDescription>
                    <label
                        onDragOver={(event) => event.preventDefault()}
                        onDrop={onDrop}
                        className="flex cursor-pointer flex-col items-center gap-1 rounded-lg border border-dashed border-input px-4 py-6 text-center transition-colors hover:bg-muted has-focus-visible:border-ring has-focus-visible:ring-[3px] has-focus-visible:ring-ring/50"
                    >
                        <input
                            name="file"
                            type="file"
                            accept="application/pdf,.pdf"
                            className="sr-only"
                            aria-invalid={error ? true : undefined}
                            aria-describedby={error ? 'extract-line extract-error' : 'extract-line'}
                            onChange={(event) => pick(event.currentTarget.files)}
                        />
                        <UploadIcon aria-hidden className="size-5 text-muted-foreground" />
                        <span className="font-medium">{k.pick}</span>
                        {name && <span className="text-sm break-all text-muted-foreground">{name}</span>}
                    </label>
                    <FieldError id="extract-error">{error}</FieldError>
                </Field>
            </CardContent>
            <Footer back="/overname/code" label={o.send} processing={!form.data.file || form.processing} />
        </form>
    );
}
