// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import { AccountLayout } from '@/components/account-layout';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Field, FieldDescription, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { useMessages, validationMessage } from '@/lang';
import { useForm } from '@/lib/form';
import { getPasskey, type RequestOptions } from '@/passkey';

interface Props {
    name: string;
    email: string;
    /** The new address that waits for its confirmation link. */
    pendingEmail: string | null;
    /** Congressus keeps the name and the address of a synced member, who changes them there. */
    synced: boolean;
    /** The challenge to sign in afresh with a passkey before a new address; null without a passkey. */
    confirm: RequestOptions | null;
    /** A user without a passkey signs in again at the vereniging's issuer first. */
    issuer: boolean;
    /** That issuer sign-in happened in the last minutes. */
    reauthenticated: boolean;
}

/**
 * The person's own name and e-mail address. A new address asks a fresh sign-in (ASVS 5.0 7.5.1)
 * and counts only after its confirmation link is opened.
 */
export default function Profiel({ name, email, pendingEmail, synced, confirm, issuer, reauthenticated }: Props) {
    const t = useMessages();
    const m = t.myAccount;
    const page = usePage<{ errors: Record<string, string> }>();
    const { errors } = page.props;
    const renamed = page.flash.renamed === true;
    const form = useForm({ name });
    const [newEmail, setNewEmail] = useState('');
    const [busy, setBusy] = useState(false);
    const [cancelled, setCancelled] = useState(false);
    const needsIssuer = confirm === null && issuer && !reauthenticated;
    const canChangeEmail = !synced && (confirm !== null || issuer);
    const emailError = errors.email && validationMessage(t, errors.email);
    const alert = cancelled
        ? m.cancelled
        : page.flash.issuer !== undefined
          ? t.signIn.issuer.refused
          : errors.credential
            ? validationMessage(t, errors.credential)
            : null;

    async function askEmail() {
        setBusy(true);
        setCancelled(false);
        try {
            const confirmation = confirm === null ? undefined : await getPasskey(confirm);
            router.post(
                '/account/e-mail',
                { email: newEmail, confirmation },
                { preserveScroll: true, onSuccess: () => setNewEmail(''), onFinish: () => setBusy(false) },
            );
        } catch {
            setCancelled(true);
            setBusy(false);
        }
    }

    return (
        <AccountLayout current="profiel">
            <FieldGroup>
                {!synced && (
                    <form
                        className="flex flex-col gap-4"
                        onSubmit={(event) => {
                            event.preventDefault();
                            form.put('/account/profiel', { preserveScroll: true });
                        }}
                    >
                        <Field data-invalid={form.errors.name ? true : undefined}>
                            <FieldLabel htmlFor="profile-name">{t.common.name}</FieldLabel>
                            <Input
                                id="profile-name"
                                value={form.data.name}
                                onChange={(event) => form.setData('name', event.target.value)}
                                required
                                maxLength={200}
                                autoComplete="name"
                                aria-invalid={form.errors.name ? true : undefined}
                            />
                            <FieldError>{form.errors.name && validationMessage(t, form.errors.name)}</FieldError>
                        </Field>
                        <div className="flex flex-wrap items-center gap-3">
                            <Button type="submit" disabled={form.processing}>
                                {t.common.save}
                            </Button>
                            <p role="status" className="text-sm text-muted-foreground">
                                {renamed && !form.isDirty ? t.vereniging.saved : ''}
                            </p>
                        </div>
                    </form>
                )}

                <div className="flex flex-col gap-2">
                    <dl className="flex flex-col gap-4">
                        {synced && (
                            <div className="flex flex-col gap-1">
                                <dt className="text-sm font-medium">{t.common.name}</dt>
                                <dd className="wrap-anywhere">{name}</dd>
                            </div>
                        )}
                        <div className="flex flex-col gap-1">
                            <dt className="text-sm font-medium">{t.common.email}</dt>
                            <dd className="wrap-anywhere">{email}</dd>
                        </div>
                    </dl>
                    {synced && <FieldDescription>{m.syncedWhy}</FieldDescription>}
                </div>

                <p role="status" className="text-sm empty:hidden">
                    {pendingEmail !== null ? m.emailWaits(pendingEmail) : ''}
                </p>

                {canChangeEmail && (
                    <form
                        className="flex flex-col gap-4"
                        onSubmit={(event) => {
                            event.preventDefault();
                            if (needsIssuer) {
                                router.post('/account/passkeys/issuer', { back: 'profiel' });
                            } else {
                                void askEmail();
                            }
                        }}
                    >
                        <div role="alert" aria-live="assertive" className="empty:hidden">
                            {alert && (
                                <Alert variant={errors.credential ? 'destructive' : 'default'}>
                                    <AlertDescription>{alert}</AlertDescription>
                                </Alert>
                            )}
                        </div>
                        {needsIssuer ? (
                            <p>{m.issuerFirst}</p>
                        ) : (
                            <Field data-invalid={emailError ? true : undefined}>
                                <FieldLabel htmlFor="profile-new-email">{m.newEmail}</FieldLabel>
                                <Input
                                    id="profile-new-email"
                                    type="email"
                                    value={newEmail}
                                    onChange={(event) => setNewEmail(event.target.value)}
                                    required
                                    maxLength={254}
                                    autoComplete="email"
                                    aria-invalid={emailError ? true : undefined}
                                />
                                <FieldError>{emailError}</FieldError>
                            </Field>
                        )}
                        <Button type="submit" variant="outline" className="self-start" disabled={busy}>
                            {needsIssuer ? m.next : m.sendLink}
                        </Button>
                    </form>
                )}
            </FieldGroup>
        </AccountLayout>
    );
}
