// SPDX-FileCopyrightText: shadcn
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router, usePage } from '@inertiajs/react';
import { useEffect, useId } from 'react';

import { Hint } from '@/components/hint';
import { PasskeyIcon } from '@/components/passkey-icon';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { VerenigingAvatar } from '@/components/vereniging-avatar';
import { type ListedVereniging, signInVia } from '@/components/vereniging-picker';
import { useMessages, validationMessage } from '@/lang';
import {
    conditionalMediationAvailable,
    failureMessage,
    forgetUnknownPasskey,
    getPasskey,
    type RequestOptions,
    usePasskeyCeremony,
    usePasskeysSupported,
} from '@/passkey';
import { Form } from '@/lib/form';

// shadcn/ui block login-03, for one sign-in screen (docs/ARCHITECTURE.md 4.4): no password. A
// passkey signs in from the field's autofill (conditional mediation) or the button; POST /sign-in
// sends an address at a verified domain to its issuer and every other address to the same choice
// of a passkey or the vereniging's own sign-in. The vereniging this browser used last is one click.
export function LoginForm({ options, last }: { options: RequestOptions; last: ListedVereniging | null }) {
    const t = useMessages();
    const emailId = useId();
    const page = usePage<{ errors: Record<string, string> }>();
    // The autofill posts outside the Form, so its refusal is in the page's errors.
    const refused = page.props.errors.credential ?? page.props.errors.vereniging;
    const issuerRefused = page.flash.issuer;
    const issuerMessages: Partial<Record<string, string>> = t.signIn.issuer;
    const issuerMessage =
        typeof issuerRefused === 'string' ? (issuerMessages[issuerRefused] ?? t.signIn.issuer.refused) : null;

    const supported = usePasskeysSupported();
    const { busy, failure, run } = usePasskeyCeremony();
    const signIn = (answer: Awaited<ReturnType<typeof getPasskey>>, done?: () => void) =>
        router.post('/sign-in/passkey', answer, {
            onError: (errors) => forgetUnknownPasskey(errors, options, answer),
            onFinish: done,
        });

    // The autofill offers the passkey until the page goes, and again after a prompt of the button
    // ended, which aborted it.
    useEffect(() => {
        const abort = new AbortController();
        void (async () => {
            if (!(await conditionalMediationAvailable())) {
                return;
            }
            try {
                signIn(await getPasskey(options, { signal: abort.signal, conditional: true }));
            } catch {
                // Aborted or dismissed: the address and Verder still work.
            }
        })();
        return () => abort.abort();
    }, [options, failure]);

    return (
        <Card>
            <CardHeader className="text-center">
                <CardTitle className="text-xl">
                    <h1>{t.signIn.title}</h1>
                </CardTitle>
            </CardHeader>
            <CardContent>
                <Form action="/sign-in" method="post">
                    {({ errors }) => (
                        <FieldGroup>
                            <Field data-invalid={errors.email ? true : undefined}>
                                <FieldLabel htmlFor={emailId}>{t.signIn.email}</FieldLabel>
                                <Input
                                    id={emailId}
                                    name="email"
                                    type="email"
                                    autoComplete="username webauthn"
                                    required
                                    aria-invalid={errors.email ? true : undefined}
                                />
                                <FieldError>{errors.email && validationMessage(t, errors.email)}</FieldError>
                            </Field>
                            <Button type="submit">{t.signIn.continue}</Button>
                            <div className="flex items-center gap-3 text-sm text-muted-foreground">
                                <span className="h-px flex-1 bg-border" />
                                {t.signIn.or}
                                <span className="h-px flex-1 bg-border" />
                            </div>
                            <div className="flex items-center gap-2">
                                <Button
                                    type="button"
                                    variant="outline"
                                    className="flex-1"
                                    disabled={busy || supported !== true}
                                    aria-busy={supported === undefined || busy}
                                    onClick={() => run((signal) => getPasskey(options, { signal }), signIn)}
                                >
                                    <PasskeyIcon supported={supported} />
                                    {t.signIn.withPasskey}
                                </Button>
                                {supported === false && <Hint text={t.passkey.unsupported} />}
                            </div>
                            {last && (
                                <Button type="button" variant="outline" onClick={() => signInVia(last.id)}>
                                    <VerenigingAvatar name={last.name} logo={last.logo} size="sm" />
                                    {t.signIn.via(last.name)}
                                </Button>
                            )}
                            <div aria-live="polite">
                                {failure && (
                                    <Alert variant="destructive">
                                        <AlertDescription>
                                            {failureMessage(t, failure, t.passkey.cancelled)}
                                        </AlertDescription>
                                    </Alert>
                                )}
                                {issuerMessage && (
                                    <Alert variant="destructive">
                                        <AlertDescription>{issuerMessage}</AlertDescription>
                                    </Alert>
                                )}
                                {refused && (
                                    <Alert variant="destructive">
                                        <AlertDescription>{validationMessage(t, refused)}</AlertDescription>
                                    </Alert>
                                )}
                            </div>
                        </FieldGroup>
                    )}
                </Form>
            </CardContent>
        </Card>
    );
}
