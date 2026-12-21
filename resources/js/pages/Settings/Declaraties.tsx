// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router, usePage } from '@inertiajs/react';
import { useId, useState } from 'react';

import { Hint } from '@/components/hint';
import { SettingsLayout, SettingsSection } from '@/components/settings-layout';
import { Card, CardContent, CardFooter } from '@/components/ui/card';
import { Button } from '@/components/ui/button';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { InputGroup, InputGroupAddon, InputGroupInput } from '@/components/ui/input-group';
import { useMessages, validationMessage } from '@/lang';
import { useVerenigingSections } from '@/lib/settings-sections';

const SETTINGS = '/settings/declaraties';

interface Props {
    canViewUsers: boolean;
    canConfigure: boolean;
    /** The days after its expense within which a declaratie is on time. */
    deadlineDays: number;
}

/** The deadline for declaraties, which the penningmeester sets (docs/ARCHITECTURE.md 4.5). */
export default function Declaraties({ canViewUsers, canConfigure, deadlineDays }: Props) {
    const t = useMessages();
    const d = t.declaraties;
    const { errors } = usePage().props;
    const [value, setValue] = useState(String(deadlineDays));
    const id = useId();
    return (
        <SettingsLayout
            title={t.settings.vereniging.title}
            sections={useVerenigingSections(canViewUsers)}
            current={SETTINGS}
        >
            <SettingsSection id="termijn" title={d.deadline} hint={<Hint text={d.deadlineHint} />}>
                <Card>
                    {canConfigure ? (
                        <form
                            className="contents"
                            onSubmit={(event) => {
                                event.preventDefault();
                                router.put(SETTINGS, { days: Number(value) }, { preserveScroll: true });
                            }}
                        >
                            <CardContent>
                                <Field data-invalid={errors.days ? true : undefined}>
                                    <FieldLabel htmlFor={id}>{d.deadlineDays}</FieldLabel>
                                    <InputGroup className="max-w-36">
                                        <InputGroupInput
                                            id={id}
                                            inputMode="numeric"
                                            value={value}
                                            onChange={(event) => setValue(event.target.value)}
                                            required
                                            aria-invalid={errors.days ? true : undefined}
                                            className="text-right tabular-nums"
                                        />
                                        <InputGroupAddon align="inline-end">{d.days}</InputGroupAddon>
                                    </InputGroup>
                                    <FieldError>{errors.days && validationMessage(t, errors.days)}</FieldError>
                                </Field>
                            </CardContent>
                            <CardFooter className="justify-end border-t">
                                <Button type="submit" disabled={value === String(deadlineDays)}>
                                    {t.common.save}
                                </Button>
                            </CardFooter>
                        </form>
                    ) : (
                        <CardContent>
                            <p className="tabular-nums">
                                {deadlineDays} {d.days}
                            </p>
                        </CardContent>
                    )}
                </Card>
            </SettingsSection>
        </SettingsLayout>
    );
}
