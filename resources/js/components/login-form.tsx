// SPDX-FileCopyrightText: shadcn
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Form, router, usePage } from '@inertiajs/react';
import { useEffect, useId } from 'react';

import { Alert, AlertDescription } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { useMessages, validationMessage } from '@/lang';
import { conditionalMediationAvailable, forgetUnknownPasskey, getPasskey, type RequestOptions } from '@/passkey';

// shadcn/ui block login-03, for sign-in by e-mail first (docs/ARCHITECTURE.md 4.4): no password, no
// provider buttons. POST /sign-in sends an address at a domain its vereniging verified to that
// vereniging's issuer and every other address to the passkey prompt. The browser also offers the
// user's passkeys in the field's autofill (conditional mediation), and picking one signs in without
// Verder.
export function LoginForm({ options }: { options: RequestOptions }) {
    const t = useMessages();
    const emailId = useId();
    const page = usePage<{ errors: Record<string, string> }>();
    // The autofill posts outside the Form, so its refusal is in the page's errors.
    const refused = page.props.errors.credential;
    const issuerRefused = page.flash.issuer;
    const issuerMessages: Partial<Record<string, string>> = t.signIn.issuer;
    const issuerMessage =
        typeof issuerRefused === 'string' ? (issuerMessages[issuerRefused] ?? t.signIn.issuer.refused) : null;

    useEffect(() => {
        // A pending conditional request blocks the next page's prompt, so it ends with this page.
        const abort = new AbortController();
        void (async () => {
            if (!(await conditionalMediationAvailable())) {
                return;
            }
            try {
                const answer = await getPasskey(options, { signal: abort.signal, conditional: true });
                router.post('/sign-in/passkey', answer, {
                    onError: (errors) => forgetUnknownPasskey(errors, options, answer),
                });
            } catch {
                // Aborted or dismissed: the address and Verder still work.
            }
        })();
        return () => abort.abort();
    }, [options]);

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
                            <div aria-live="polite">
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
