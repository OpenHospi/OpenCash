// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { Head, Link } from '@inertiajs/react';
import { CheckIcon, CircleAlertIcon, FingerprintIcon } from 'lucide-react';
import { REGEXP_ONLY_DIGITS } from 'input-otp';
import { useEffect, useId, useState } from 'react';

import mark from '../../../../../assets/brand/opencash-mark.svg';
import { LanguageSwitch } from '@/components/LanguageSwitch';
import { RecoveryCodesList } from '@/components/recovery-codes';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardFooter, CardHeader } from '@/components/ui/card';
import { Checkbox } from '@/components/ui/checkbox';
import { Field, FieldDescription, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { InputOTP, InputOTPGroup, InputOTPSlot } from '@/components/ui/input-otp';
import { Progress } from '@/components/ui/progress';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Textarea } from '@/components/ui/textarea';
import { DatePicker } from '@/components/DatePicker';
import { useMessages } from '@/lang';

const TOTAL = 8;

interface Code {
    error: 'wrong' | 'expired' | 'blocked' | null;
    attemptsLeft: number;
    resendIn: number;
}

interface Props {
    step: number;
    noKvk: boolean;
    roles: string[];
    email: string;
    code: Code;
    recoveryCodes: string[];
}

/** Walks a new vereniging through the signup of docs/ARCHITECTURE.md 4.3, one step per page. */
export default function Aanmelden({ step, noKvk, roles, email, code, recoveryCodes }: Props) {
    const whyId = useId();
    const [kept, setKept] = useState(false);
    const t = useMessages();
    const s = t.signup;
    const titles = [
        s.steps.email,
        s.steps.code,
        s.steps.passkey,
        s.steps.herstelcodes,
        s.steps.vereniging,
        s.steps.boekjaar,
        s.steps.overeenkomst,
        s.steps.klaar,
    ];
    const href = (to: number) => `/_fixtures/aanmelden?stap=${to}${noKvk ? '&kvk=geen' : ''}`;

    return (
        <>
            <Head title={s.title} />
            <main className="flex min-h-svh flex-col items-center justify-center gap-6 bg-muted p-6 md:p-10">
                <div className="flex w-full max-w-md flex-col gap-6">
                    <p className="flex items-center gap-2 self-center text-lg font-extrabold tracking-tight">
                        <img src={mark} alt="" className="size-8" />
                        OpenCash
                    </p>
                    <Card>
                        <CardHeader>
                            <CardDescription>{s.step(step, TOTAL)}</CardDescription>
                            <h1 className="text-xl font-semibold">{step === TOTAL ? s.done : titles[step - 1]}</h1>
                            <Progress value={(step / TOTAL) * 100} aria-label={s.step(step, TOTAL)} />
                        </CardHeader>
                        <form onSubmit={(event) => event.preventDefault()} className="flex flex-col gap-6">
                            <CardContent>
                                {step === 1 && (
                                    <FieldGroup>
                                        <Field>
                                            <FieldLabel htmlFor="own-name">{t.common.name}</FieldLabel>
                                            <Input id="own-name" required autoComplete="name" />
                                        </Field>
                                        <Field>
                                            <FieldLabel htmlFor="own-email">{t.common.email}</FieldLabel>
                                            <Input id="own-email" type="email" required autoComplete="email" />
                                        </Field>
                                    </FieldGroup>
                                )}
                                {step === 2 && <CodeStep email={email} code={code} />}
                                {step === 3 && (
                                    <Button type="button" className="w-full">
                                        <FingerprintIcon data-icon="inline-start" />
                                        {t.enrol.button}
                                    </Button>
                                )}
                                {step === 4 && (
                                    <RecoveryCodesList
                                        codes={recoveryCodes}
                                        vereniging={null}
                                        whyId={whyId}
                                        onKept={() => setKept(true)}
                                    />
                                )}
                                {step === 5 && (
                                    <FieldGroup>
                                        <Field>
                                            <FieldLabel htmlFor="name">{s.name}</FieldLabel>
                                            <Input id="name" required autoComplete="organization" />
                                        </Field>
                                        {noKvk ? (
                                            <>
                                                <Field>
                                                    <FieldLabel htmlFor="about">{s.about}</FieldLabel>
                                                    <Textarea id="about" required />
                                                </Field>
                                                <Field>
                                                    <FieldLabel htmlFor="link">{s.link}</FieldLabel>
                                                    <Input id="link" type="url" required />
                                                </Field>
                                            </>
                                        ) : (
                                            <Field>
                                                <FieldLabel htmlFor="kvk">{s.kvk}</FieldLabel>
                                                <Input
                                                    id="kvk"
                                                    inputMode="numeric"
                                                    pattern="[0-9]{8}"
                                                    maxLength={8}
                                                    required
                                                    className="tabular-nums"
                                                />
                                            </Field>
                                        )}
                                        <Field orientation="horizontal">
                                            <Checkbox
                                                id="no-kvk"
                                                checked={noKvk}
                                                onCheckedChange={() =>
                                                    window.location.assign(
                                                        noKvk
                                                            ? '/_fixtures/aanmelden?stap=5'
                                                            : '/_fixtures/aanmelden?stap=5&kvk=geen',
                                                    )
                                                }
                                                aria-describedby="no-kvk-why"
                                            />
                                            <div className="flex flex-col gap-1">
                                                <FieldLabel htmlFor="no-kvk" className="font-normal">
                                                    {s.noKvk}
                                                </FieldLabel>
                                                <FieldDescription id="no-kvk-why">{s.noKvkWhy}</FieldDescription>
                                            </div>
                                        </Field>
                                        <Field>
                                            <FieldLabel htmlFor="city">{s.city}</FieldLabel>
                                            <Input id="city" required autoComplete="address-level2" />
                                        </Field>
                                        <Field>
                                            <FieldLabel htmlFor="role">{s.role}</FieldLabel>
                                            <Select items={roles.map((role) => ({ value: role, label: role }))}>
                                                <SelectTrigger id="role" className="w-full">
                                                    <SelectValue />
                                                </SelectTrigger>
                                                <SelectContent>
                                                    {roles.map((role) => (
                                                        <SelectItem key={role} value={role}>
                                                            {role}
                                                        </SelectItem>
                                                    ))}
                                                </SelectContent>
                                            </Select>
                                        </Field>
                                    </FieldGroup>
                                )}
                                {step === 6 && (
                                    <FieldGroup>
                                        <DatePicker name="yearStart" label={s.yearStart} />
                                        <FieldDescription className="-mt-4">{s.yearStartHint}</FieldDescription>
                                        <Field>
                                            <FieldLabel htmlFor="address">{s.address}</FieldLabel>
                                            <Input id="address" type="email" placeholder="bestuur@" required />
                                        </Field>
                                    </FieldGroup>
                                )}
                                {step === 7 && (
                                    <FieldGroup>
                                        <Button
                                            variant="link"
                                            className="self-start px-0"
                                            nativeButton={false}
                                            render={<a href="/_fixtures/aanmelden?stap=7" />}
                                        >
                                            {s.read}
                                        </Button>
                                        <Field>
                                            <FieldLabel htmlFor="authority">{s.authority}</FieldLabel>
                                            <Input id="authority" required />
                                        </Field>
                                        <Field>
                                            <FieldLabel htmlFor="second">{s.second}</FieldLabel>
                                            <Input id="second" type="email" required aria-describedby="second-why" />
                                            <FieldDescription id="second-why">{s.secondWhy}</FieldDescription>
                                        </Field>
                                        <Field orientation="horizontal">
                                            <Checkbox id="accept" required />
                                            <FieldLabel htmlFor="accept" className="font-normal">
                                                {s.accept}
                                            </FieldLabel>
                                        </Field>
                                    </FieldGroup>
                                )}
                                {step === TOTAL && (
                                    <p className="flex gap-2">
                                        <CheckIcon className="mt-1 size-4 shrink-0 text-primary" />
                                        {s.doneLine}
                                    </p>
                                )}
                            </CardContent>
                            <CardFooter className="justify-between gap-2">
                                {step > 1 && step < TOTAL ? (
                                    <Button
                                        variant="ghost"
                                        nativeButton={false}
                                        render={<Link href={href(step - 1)} />}
                                    >
                                        {s.back}
                                    </Button>
                                ) : (
                                    <span />
                                )}
                                {step === 4 && !kept ? (
                                    <Button
                                        type="button"
                                        className="aria-disabled:cursor-not-allowed aria-disabled:opacity-50"
                                        disabled
                                        focusableWhenDisabled
                                        aria-describedby={whyId}
                                    >
                                        {s.next}
                                    </Button>
                                ) : step < TOTAL ? (
                                    <Button nativeButton={false} render={<Link href={href(step + 1)} />}>
                                        {s.next}
                                    </Button>
                                ) : (
                                    <Button
                                        nativeButton={false}
                                        render={<Link href="/_fixtures/home?banner=pending" />}
                                    >
                                        {s.start}
                                    </Button>
                                )}
                            </CardFooter>
                        </form>
                    </Card>
                    <div className="self-center">
                        <LanguageSwitch />
                    </div>
                </div>
            </main>
        </>
    );
}

/** Asks for the six-digit code from the confirmation e-mail, with a countdown before a new code. */
function CodeStep({ email, code }: { email: string; code: Code }) {
    const s = useMessages().signup;
    const [wait, setWait] = useState(code.resendIn);
    useEffect(() => {
        if (wait <= 0) return;
        const timer = setTimeout(() => setWait(wait - 1), 1000);
        return () => clearTimeout(timer);
    }, [wait]);
    const error =
        code.error === 'wrong'
            ? s.codeWrong(code.attemptsLeft)
            : code.error === 'expired'
              ? s.codeExpired
              : code.error === 'blocked'
                ? s.codeBlocked
                : null;

    return (
        <FieldGroup>
            <Field data-invalid={error !== null || undefined}>
                <FieldLabel htmlFor="code">{s.codeLabel}</FieldLabel>
                <FieldDescription id="code-line">{s.codeLine(email)}</FieldDescription>
                <InputOTP
                    id="code"
                    name="code"
                    maxLength={6}
                    pattern={REGEXP_ONLY_DIGITS}
                    inputMode="numeric"
                    autoComplete="one-time-code"
                    disabled={code.error === 'blocked'}
                    aria-invalid={error !== null || undefined}
                    aria-describedby={error ? 'code-line code-error' : 'code-line'}
                >
                    <InputOTPGroup>
                        {[0, 1, 2, 3, 4, 5].map((index) => (
                            <InputOTPSlot
                                key={index}
                                index={index}
                                aria-invalid={error !== null || undefined}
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
                <Button type="button" variant="outline" disabled={wait > 0}>
                    {s.resend}
                </Button>
                {wait > 0 && <span className="text-sm text-muted-foreground tabular-nums">{s.resendIn(wait)}</span>}
            </div>
        </FieldGroup>
    );
}
