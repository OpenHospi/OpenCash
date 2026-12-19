// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router, usePage } from '@inertiajs/react';
import { InfoIcon } from 'lucide-react';
import { useId, useState } from 'react';

import { SettingsLayout } from '@/components/settings-layout';
import { Button } from '@/components/ui/button';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { InputGroup, InputGroupAddon, InputGroupInput } from '@/components/ui/input-group';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip';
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
    const hint = (
        <Tooltip>
            <TooltipTrigger
                render={<Button type="button" variant="ghost" size="icon-sm" aria-label={d.deadlineHint} />}
            >
                <InfoIcon />
            </TooltipTrigger>
            <TooltipContent>{d.deadlineHint}</TooltipContent>
        </Tooltip>
    );

    return (
        <SettingsLayout
            title={t.settings.vereniging.title}
            sections={useVerenigingSections(canViewUsers)}
            current={SETTINGS}
        >
            {canConfigure ? (
                <form
                    className="flex flex-wrap items-end gap-2"
                    onSubmit={(event) => {
                        event.preventDefault();
                        router.put(SETTINGS, { days: Number(value) }, { preserveScroll: true });
                    }}
                >
                    <Field data-invalid={errors.days ? true : undefined} className="w-auto">
                        <div className="flex items-center gap-1">
                            <FieldLabel htmlFor={id}>{d.deadline}</FieldLabel>
                            {hint}
                        </div>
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
                    <Button type="submit" variant="outline">
                        {t.common.save}
                    </Button>
                </form>
            ) : (
                <p className="flex items-center gap-1 text-sm">
                    <span className="text-muted-foreground">{d.deadline}</span>
                    <span className="tabular-nums">
                        {deadlineDays} {d.days}
                    </span>
                    {hint}
                </p>
            )}
        </SettingsLayout>
    );
}
