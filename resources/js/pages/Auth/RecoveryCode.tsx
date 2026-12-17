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

/** Asks for the code the recovery e-mailed, which works only in this browser for 10 minutes. */
export default function RecoveryCode({ slug }: { vereniging: string; slug: string }) {
    const t = useMessages();
    const codeId = useId();

    return (
        <AuthFrame title={t.recover.codeTitle}>
            <Card>
                <CardHeader className="text-center">
                    <CardTitle className="text-xl">
                        <h1>{t.recover.codeTitle}</h1>
                    </CardTitle>
                    <CardDescription>{t.recover.codeDescription}</CardDescription>
                </CardHeader>
                <CardContent>
                    <Form action={`/v/${slug}/recovery/code`} method="post" resetOnError>
                        {({ errors, processing }) => (
                            <FieldGroup>
                                <Field data-invalid={errors.code ? true : undefined}>
                                    <FieldLabel htmlFor={codeId}>{t.recover.emailedCode}</FieldLabel>
                                    <Input
                                        id={codeId}
                                        name="code"
                                        inputMode="numeric"
                                        autoComplete="one-time-code"
                                        maxLength={6}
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
            <Link href={`/v/${slug}/recovery`} className="self-center text-sm underline underline-offset-4">
                {t.recover.again}
            </Link>
        </AuthFrame>
    );
}
