// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { SettingsLayout } from '@/components/settings-layout';
import { Field, FieldDescription, FieldGroup, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { useMessages } from '@/lang';

interface Props {
    section: 'profiel';
    data: { name: string; email: string };
}

/** The signed-in person's profile, the one own setting without a real page yet. */
export default function Account({ data }: Props) {
    const t = useMessages();
    const href = '/_fixtures/account/profiel';

    return (
        <SettingsLayout
            title={t.settings.myAccount.title}
            sections={[{ href, label: t.settings.myAccount.sections.profiel }]}
            current={href}
        >
            <FieldGroup>
                <Field>
                    <FieldLabel htmlFor="profile-name">{t.common.name}</FieldLabel>
                    <Input id="profile-name" defaultValue={data.name} readOnly aria-describedby="profile-why" />
                </Field>
                <Field>
                    <FieldLabel htmlFor="profile-email">{t.common.email}</FieldLabel>
                    <Input
                        id="profile-email"
                        type="email"
                        defaultValue={data.email}
                        readOnly
                        aria-describedby="profile-why"
                    />
                </Field>
                <FieldDescription id="profile-why">{t.myAccount.readOnlyWhy}</FieldDescription>
            </FieldGroup>
        </SettingsLayout>
    );
}
