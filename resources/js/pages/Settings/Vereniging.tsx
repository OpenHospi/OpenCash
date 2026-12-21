// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, usePage } from '@inertiajs/react';

import { Hint } from '@/components/hint';
import { type KvkLookedUp, KvkNumberRequest } from '@/components/kvk-number-request';
import { SettingsLayout, SettingsSection } from '@/components/settings-layout';
import { LogoCard, type Logo } from '@/components/logo-card';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardFooter } from '@/components/ui/card';
import { Field, FieldDescription, FieldError, FieldGroup, FieldLabel, FieldTitle } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { useMessages, validationMessage } from '@/lang';
import { useForm } from '@/lib/form';
import { useVerenigingSections } from '@/lib/settings-sections';

const SETTINGS = '/settings/vereniging';

interface Props {
    name: string;
    /** Null for a vereniging without a KvK registration. */
    kvk: string | null;
    /** The general e-mail address of the vereniging; null when the signup gave none. */
    notices: string | null;
    /** The bestuur changes the name and the address; nobody changes the KvK number here. */
    canEdit: boolean;
    /** The bestuur of a vereniging without a KvK number may ask the OpenCash team for one. */
    canAskKvk: boolean;
    kvkLookedUp: KvkLookedUp | null;
    kvkAsked: { number: string } | null;
    kvkRejected: { number: string; reason: string } | null;
    /** The newest logo with the team's decision on it. */
    logo: Logo | null;
    /** The bestuur uploads a logo. */
    canUpload: boolean;
}

/** The vereniging's own details (the name, the general e-mail address, the KvK number) and its logo. */
export default function Vereniging({
    name,
    kvk,
    notices,
    canEdit,
    canAskKvk,
    kvkLookedUp,
    kvkAsked,
    kvkRejected,
    logo,
    canUpload,
}: Props) {
    const t = useMessages();
    const v = t.vereniging;
    const changed = usePage().flash.changed === true;
    const form = useForm({ name, notices: notices ?? '' });
    const error = (field: 'name' | 'notices') => form.errors[field] && validationMessage(t, form.errors[field]);

    return (
        <SettingsLayout title={t.settings.vereniging.title} sections={useVerenigingSections()} current={SETTINGS}>
            <SettingsSection id="gegevens" title={v.details}>
                <Card>
                    <form
                        className="contents"
                        onSubmit={(event) => {
                            event.preventDefault();
                            form.put(SETTINGS, { preserveScroll: true });
                        }}
                    >
                        <CardContent>
                            <FieldGroup>
                                <Field data-invalid={form.errors.name ? true : undefined}>
                                    <FieldLabel htmlFor="vereniging-name">{v.name}</FieldLabel>
                                    <Input
                                        id="vereniging-name"
                                        value={form.data.name}
                                        onChange={(event) => form.setData('name', event.target.value)}
                                        readOnly={!canEdit}
                                        required
                                        maxLength={200}
                                        autoComplete="organization"
                                        aria-invalid={form.errors.name ? true : undefined}
                                    />
                                    <FieldError>{error('name')}</FieldError>
                                </Field>
                                <Field data-invalid={form.errors.notices ? true : undefined}>
                                    <FieldLabel htmlFor="vereniging-notices">
                                        <span className="flex items-center gap-1">
                                            {t.signup.address}
                                            <Hint text={t.signup.addressHint} />
                                        </span>
                                    </FieldLabel>
                                    <Input
                                        id="vereniging-notices"
                                        type="email"
                                        value={form.data.notices}
                                        onChange={(event) => form.setData('notices', event.target.value)}
                                        readOnly={!canEdit}
                                        required
                                        maxLength={254}
                                        autoComplete="email"
                                        aria-invalid={form.errors.notices ? true : undefined}
                                    />
                                    <FieldError>{error('notices')}</FieldError>
                                </Field>
                                {(kvk !== null || (!canAskKvk && !kvkAsked)) && (
                                    <Field>
                                        <FieldTitle>{v.kvk}</FieldTitle>
                                        <p className="tabular-nums">{kvk ?? v.noKvk}</p>
                                        {kvk !== null && (
                                            <FieldDescription>
                                                {v.kvkWhy}{' '}
                                                <Link href="/contact" className="underline underline-offset-4">
                                                    {v.kvkContact}
                                                </Link>
                                            </FieldDescription>
                                        )}
                                    </Field>
                                )}
                            </FieldGroup>
                        </CardContent>
                        {canEdit && (
                            <CardFooter className="justify-end gap-3 border-t">
                                <p role="status" className="text-sm text-muted-foreground">
                                    {changed && !form.isDirty ? v.saved : ''}
                                </p>
                                <Button type="submit" disabled={form.processing}>
                                    {t.common.save}
                                </Button>
                            </CardFooter>
                        )}
                    </form>
                </Card>
            </SettingsSection>
            <SettingsSection id="logo" title={t.logo.title} hint={<Hint text={t.logo.public} />}>
                <LogoCard logo={logo} canUpload={canUpload} />
            </SettingsSection>
            <KvkNumberRequest
                name={name}
                canAsk={canAskKvk}
                lookedUp={kvkLookedUp}
                asked={kvkAsked}
                rejected={kvkRejected}
            />
        </SettingsLayout>
    );
}
