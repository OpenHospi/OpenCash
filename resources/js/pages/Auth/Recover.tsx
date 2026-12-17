// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Form, Link } from '@inertiajs/react';
import { useId } from 'react';

import { AuthFrame } from '@/components/auth-frame';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { useMessages, validationMessage } from '@/lang';

/** Starts the recovery of an account that lost every passkey: the e-mail address and a recovery code. */
export default function Recover({ vereniging, slug }: { vereniging: string; slug: string }) {
    const t = useMessages();
    const emailId = useId();
    const codeId = useId();

    return (
        <AuthFrame title={t.recover.title}>
            <Card>
                <CardHeader className="text-center">
                    <CardTitle className="text-xl">
                        <h1>{t.recover.title}</h1>
                    </CardTitle>
                    <CardDescription>{t.recover.description(vereniging)}</CardDescription>
                </CardHeader>
                <CardContent>
                    <Form action={`/v/${slug}/recovery`} method="post">
                        {({ errors, processing }) => (
                            <FieldGroup>
                                <Field data-invalid={errors.email ? true : undefined}>
                                    <FieldLabel htmlFor={emailId}>{t.recover.email}</FieldLabel>
                                    <Input
                                        id={emailId}
                                        name="email"
                                        type="email"
                                        autoComplete="username"
                                        required
                                        aria-invalid={errors.email ? true : undefined}
                                    />
                                    <FieldError>{errors.email && validationMessage(t, errors.email)}</FieldError>
                                </Field>
                                <Field data-invalid={errors.code ? true : undefined}>
                                    <FieldLabel htmlFor={codeId}>{t.recover.code}</FieldLabel>
                                    <Input
                                        id={codeId}
                                        name="code"
                                        autoComplete="off"
                                        spellCheck={false}
                                        required
                                        aria-invalid={errors.code ? true : undefined}
                                    />
                                    <FieldError>{errors.code && validationMessage(t, errors.code)}</FieldError>
                                </Field>
                                <Button type="submit" disabled={processing}>
                                    {t.recover.continue}
                                </Button>
                            </FieldGroup>
                        )}
                    </Form>
                </CardContent>
            </Card>
            <Link href={`/v/${slug}`} className="self-center text-sm underline underline-offset-4">
                {t.recover.back}
            </Link>
        </AuthFrame>
    );
}
