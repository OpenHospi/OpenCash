// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { SettingsLayout } from '@/components/settings-layout';
import { Button } from '@/components/ui/button';
import { Field, FieldGroup, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { useMessages } from '@/lang';
import type { Messages } from '@/lang/nl';

type Section = keyof Messages['settings']['vereniging']['sections'];

interface Props {
    canEdit: boolean;
    section: 'vereniging';
    data: { name: string; kvk: string; notices: string };
}

// The vereniging's own details, the one settings section without a real page yet.
export default function Instellingen({ canEdit, data }: Props) {
    const t = useMessages();
    const sections = t.settings.vereniging.sections;
    // Rekeningschema is the real page, shown on its own fixture.
    const href = (key: Section) =>
        key === 'rekeningschema' ? '/_fixtures/rekeningschema' : `/_fixtures/instellingen/${key}`;

    return (
        <SettingsLayout
            title={t.settings.vereniging.title}
            sections={(Object.keys(sections) as Section[]).map((key) => ({ href: href(key), label: sections[key] }))}
            current={href('vereniging')}
        >
            <form onSubmit={(event) => event.preventDefault()}>
                <fieldset disabled={!canEdit} className="contents">
                    <FieldGroup>
                        <Field>
                            <FieldLabel htmlFor="vereniging-name">{t.vereniging.name}</FieldLabel>
                            <Input id="vereniging-name" defaultValue={data.name} />
                        </Field>
                        <Field>
                            <FieldLabel htmlFor="vereniging-kvk">{t.vereniging.kvk}</FieldLabel>
                            <Input
                                id="vereniging-kvk"
                                defaultValue={data.kvk}
                                inputMode="numeric"
                                className="max-w-40 tabular-nums"
                            />
                        </Field>
                        <Field>
                            <FieldLabel htmlFor="vereniging-notices">{t.vereniging.notices}</FieldLabel>
                            <Input id="vereniging-notices" type="email" defaultValue={data.notices} />
                        </Field>
                        <Button type="submit" className="self-start">
                            {t.common.save}
                        </Button>
                    </FieldGroup>
                </fieldset>
            </form>
        </SettingsLayout>
    );
}
