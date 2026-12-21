// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router } from '@inertiajs/react';
import { DownloadIcon } from 'lucide-react';
import { useRef, useState } from 'react';

import { useBoekjaar } from '@/components/boekjaar-menu';
import { DatePicker } from '@/components/DatePicker';
import { SettingsLayout, SettingsSection } from '@/components/settings-layout';
import { Button, buttonVariants } from '@/components/ui/button';
import {
    Card,
    CardAction,
    CardContent,
    CardDescription,
    CardFooter,
    CardHeader,
    CardTitle,
} from '@/components/ui/card';
import { Checkbox } from '@/components/ui/checkbox';
import { Field, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field';
import { useFormat, useMessages, validationMessage } from '@/lang';
import { useVerenigingSections } from '@/lib/settings-sections';

type Props = {
    canExport: boolean;
    /** The last day everything works, and the last day the vereniging reads only once it passed. */
    leaving: {
        leavesOn: string | null;
        readOnlyUntil: string | null;
    };
    canLeave: boolean;
    /** Whether the user may withdraw the vereniging's own notice, also during the read-only days. */
    canWithdraw: boolean;
    errors: Partial<Record<'leaves_on' | 'bewaarplicht', string>>;
};

const exportSection = '/settings/export';

// The settings section Export en opzeggen: the full export of one boekjaar as a ZIP, and the end
// date to leave OpenCash, which one bestuurslid sets and any bestuurslid withdraws until the last
// of the read-only days after it.
export default function Export({ canExport, leaving, canLeave, canWithdraw, errors }: Props) {
    const chosen = useBoekjaar();
    const t = useMessages();
    const x = t.exportExtra;
    const { date } = useFormat();
    const sections = useVerenigingSections();
    const form = useRef<HTMLFormElement>(null);
    const [bewaarplicht, setBewaarplicht] = useState(false);
    const open = canLeave && !leaving.readOnlyUntil;

    return (
        <SettingsLayout title={t.settings.vereniging.title} sections={sections} current={exportSection}>
            <SettingsSection id="export" title={t.exportAndLeave.export} line={t.exportAndLeave.exportLine}>
                <Card>
                    <CardHeader>
                        <CardTitle>
                            {t.common.boekjaar} {chosen.label}
                        </CardTitle>
                        {canExport && (
                            <CardAction>
                                <a
                                    href={`/exports/${chosen.id}`}
                                    download
                                    className={buttonVariants({ variant: 'outline' })}
                                >
                                    <DownloadIcon data-icon="inline-start" />
                                    {x.download}
                                </a>
                            </CardAction>
                        )}
                    </CardHeader>
                </Card>
            </SettingsSection>
            <SettingsSection id="opzeggen" title={t.exportAndLeave.leave}>
                <Card className="ring-destructive/30">
                    <CardHeader>
                        <CardDescription>
                            {leaving.readOnlyUntil
                                ? x.readOnlyUntil(date(leaving.readOnlyUntil))
                                : leaving.leavesOn
                                  ? x.leavesOn(date(leaving.leavesOn))
                                  : t.exportAndLeave.leaveLine}
                        </CardDescription>
                    </CardHeader>
                    {open && (
                        <form
                            className="contents"
                            ref={form}
                            onSubmit={(event) => {
                                event.preventDefault();
                                const leavesOn =
                                    form.current?.querySelector<HTMLInputElement>('input[name="leaves_on"]')?.value;
                                router.put(
                                    '/settings/vertrek',
                                    { leaves_on: leavesOn ?? '', bewaarplicht },
                                    { preserveScroll: true, onSuccess: () => setBewaarplicht(false) },
                                );
                            }}
                        >
                            <CardContent>
                                <FieldGroup>
                                    <DatePicker
                                        name="leaves_on"
                                        label={x.endDate}
                                        defaultValue={leaving.leavesOn ?? undefined}
                                        error={errors.leaves_on && validationMessage(t, errors.leaves_on)}
                                    />
                                    <Field
                                        orientation="horizontal"
                                        data-invalid={errors.bewaarplicht ? true : undefined}
                                    >
                                        <Checkbox
                                            id="bewaarplicht"
                                            checked={bewaarplicht}
                                            onCheckedChange={(checked) => setBewaarplicht(checked === true)}
                                            aria-invalid={errors.bewaarplicht ? true : undefined}
                                        />
                                        <FieldLabel htmlFor="bewaarplicht" className="font-normal">
                                            {x.confirmBewaarplicht}
                                        </FieldLabel>
                                    </Field>
                                    <FieldError>
                                        {errors.bewaarplicht && validationMessage(t, errors.bewaarplicht)}
                                    </FieldError>
                                </FieldGroup>
                            </CardContent>
                            <CardFooter className="justify-end border-t">
                                <Button type="submit" variant="destructive">
                                    {leaving.leavesOn ? x.moveButton : t.exportAndLeave.leaveButton}
                                </Button>
                            </CardFooter>
                        </form>
                    )}
                    {canWithdraw && (
                        <CardFooter>
                            <Button
                                variant="outline"
                                onClick={() => router.delete('/settings/vertrek', { preserveScroll: true })}
                            >
                                {x.withdrawButton}
                            </Button>
                        </CardFooter>
                    )}
                </Card>
            </SettingsSection>
        </SettingsLayout>
    );
}
