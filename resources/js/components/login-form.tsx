// SPDX-FileCopyrightText: shadcn
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only AND MIT

import { Form } from '@inertiajs/react';
import { useId } from 'react';

import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { useMessages, validationMessage } from '@/lang';

// shadcn/ui block login-03, for sign-in by e-mail first (docs/ARCHITECTURE.md 4.4): no password, no
// provider buttons. The e-mail address decides the next step, which #66 builds behind POST /sign-in;
// the live region below the button is where that step's passkey prompt appears.
export function LoginForm() {
    const t = useMessages();
    const emailId = useId();

    return (
        <Card>
            <CardHeader className="text-center">
                <CardTitle className="text-xl">
                    <h1>{t.signIn.title}</h1>
                </CardTitle>
                <CardDescription>{t.signIn.description}</CardDescription>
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
                            <div aria-live="polite" data-slot="passkey-prompt" />
                        </FieldGroup>
                    )}
                </Form>
            </CardContent>
        </Card>
    );
}
