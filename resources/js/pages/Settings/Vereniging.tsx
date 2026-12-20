// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, usePage } from '@inertiajs/react';

import { SettingsLayout } from '@/components/settings-layout';
import { Button } from '@/components/ui/button';
import { Field, FieldDescription, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { useMessages, validationMessage } from '@/lang';
import { useForm } from '@/lib/form';
import { useVerenigingSections } from '@/lib/settings-sections';

const SETTINGS = '/settings/vereniging';

interface Props {
    name: string;
    /** Null for a vereniging without a KvK registration. */
    kvk: string | null;
    /** The address for notices; null when the signup gave none. */
    notices: string | null;
    /** The bestuur changes the name and the address; nobody changes the KvK number here. */
    canEdit: boolean;
}

/** The vereniging's own details: the name and the address for notices, and its KvK number. */
export default function Vereniging({ name, kvk, notices, canEdit }: Props) {
    const t = useMessages();
    const v = t.vereniging;
    const changed = usePage().flash.changed === true;
    const form = useForm({ name, notices: notices ?? '' });
    const error = (field: 'name' | 'notices') => form.errors[field] && validationMessage(t, form.errors[field]);

    return (
        <SettingsLayout title={t.settings.vereniging.title} sections={useVerenigingSections()} current={SETTINGS}>
            <form
                onSubmit={(event) => {
                    event.preventDefault();
                    form.put(SETTINGS, { preserveScroll: true });
                }}
            >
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
                        <FieldLabel htmlFor="vereniging-notices">{v.notices}</FieldLabel>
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
                    <Field>
                        <FieldLabel htmlFor="vereniging-kvk">{v.kvk}</FieldLabel>
                        <Input
                            id="vereniging-kvk"
                            value={kvk ?? v.noKvk}
                            readOnly
                            className="max-w-56 tabular-nums"
                            aria-describedby={kvk === null ? undefined : 'vereniging-kvk-why'}
                        />
                        {kvk !== null && (
                            <FieldDescription id="vereniging-kvk-why">
                                {v.kvkWhy}{' '}
                                <Link href="/contact" className="underline underline-offset-4">
                                    {v.kvkContact}
                                </Link>
                            </FieldDescription>
                        )}
                    </Field>
                    {canEdit && (
                        <div className="flex flex-wrap items-center gap-3">
                            <Button type="submit" disabled={form.processing}>
                                {t.common.save}
                            </Button>
                            <p role="status" className="text-sm text-muted-foreground">
                                {changed && !form.isDirty ? v.saved : ''}
                            </p>
                        </div>
                    )}
                </FieldGroup>
            </form>
        </SettingsLayout>
    );
}
