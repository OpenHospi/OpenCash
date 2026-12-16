// SPDX-FileCopyrightText: shadcn
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only AND MIT

import { Form, router } from '@inertiajs/react';
import { useEffect, useId } from 'react';

import { Alert, AlertDescription } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { useMessages, validationMessage } from '@/lang';
import { conditionalMediationAvailable, getPasskey } from '@/passkey';

// shadcn/ui block login-03, for sign-in by e-mail first (docs/ARCHITECTURE.md 4.4): no password, no
// provider buttons. POST /sign-in answers every address with the passkey prompt; a domain that routes
// to its vereniging's issuer is #45. The browser also offers the user's passkeys in the field's
// autofill (conditional mediation), and picking one signs in without Verder.
export function LoginForm({ options }: { options: { publicKey: PublicKeyCredentialRequestOptionsJSON } }) {
    const t = useMessages();
    const emailId = useId();

    useEffect(() => {
        // A pending conditional request blocks the next page's prompt, so it ends with this page.
        const abort = new AbortController();
        void (async () => {
            if (!(await conditionalMediationAvailable())) {
                return;
            }
            try {
                const answer = await getPasskey(options, { signal: abort.signal, conditional: true });
                router.post('/sign-in/passkey', answer);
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
                                {errors.credential && (
                                    <Alert variant="destructive">
                                        <AlertDescription>{validationMessage(t, errors.credential)}</AlertDescription>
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
