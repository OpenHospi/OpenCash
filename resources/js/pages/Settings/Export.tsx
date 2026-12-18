// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router } from '@inertiajs/react';
import { DownloadIcon } from 'lucide-react';
import { useRef, useState } from 'react';

import { BoekjaarSelect, type Boekjaren } from '@/components/boekjaar-select';
import { DatePicker } from '@/components/DatePicker';
import { SettingsLayout } from '@/components/settings-layout';
import { Button, buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox } from '@/components/ui/checkbox';
import { Field, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field';
import { useFormat, useMessages, validationMessage } from '@/lang';
import { useVerenigingSections } from '@/lib/settings-sections';

type Props = {
    boekjaren: Boekjaren;
    canExport: boolean;
    /**
     * The last day everything works, the last day the vereniging reads only once it passed, and the
     * end date a bestuurslid proposed that waits for a second.
     */
    leaving: {
        leavesOn: string | null;
        readOnlyUntil: string | null;
        proposal: { leavesOn: string; by: string; byMe: boolean } | null;
    };
    canLeave: boolean;
    errors: Partial<Record<'leaves_on' | 'bewaarplicht', string>>;
};

const exportSection = '/settings/export';

// The settings section Export en opzeggen: the full export of one boekjaar as a ZIP, and the end
// date to leave OpenCash, which one bestuurslid proposes and a second confirms.
export default function Export({ boekjaren, canExport, leaving, canLeave, errors }: Props) {
    const t = useMessages();
    const x = t.exportExtra;
    const { date } = useFormat();
    const sections = useVerenigingSections();
    const form = useRef<HTMLFormElement>(null);
    const [bewaarplicht, setBewaarplicht] = useState(false);
    const { proposal } = leaving;
    const open = canLeave && !leaving.readOnlyUntil;
    const bewaarplichtField = (
        <>
            <Field orientation="horizontal" data-invalid={errors.bewaarplicht ? true : undefined}>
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
            <FieldError>{errors.bewaarplicht && validationMessage(t, errors.bewaarplicht)}</FieldError>
        </>
    );

    return (
        <SettingsLayout title={t.settings.vereniging.title} sections={sections} current={exportSection}>
            <div className="grid gap-4">
                <Card>
                    <CardHeader>
                        <CardTitle>{t.exportAndLeave.export}</CardTitle>
                        <CardDescription>{t.exportAndLeave.exportLine}</CardDescription>
                    </CardHeader>
                    <CardContent>
                        <BoekjaarSelect boekjaren={boekjaren} href={exportSection} />
                    </CardContent>
                    {canExport && (
                        <CardFooter>
                            <a href={`/exports/${boekjaren.shown}`} download className={buttonVariants()}>
                                <DownloadIcon data-icon="inline-start" />
                                {x.download}
                            </a>
                        </CardFooter>
                    )}
                </Card>
                <Card>
                    <CardHeader>
                        <CardTitle>{t.exportAndLeave.leave}</CardTitle>
                        <CardDescription>
                            {leaving.readOnlyUntil
                                ? x.readOnlyUntil(date(leaving.readOnlyUntil))
                                : leaving.leavesOn
                                  ? x.leavesOn(date(leaving.leavesOn))
                                  : t.exportAndLeave.leaveLine}
                        </CardDescription>
                    </CardHeader>
                    {proposal && (
                        <CardContent>
                            <p className="text-sm">
                                {proposal.byMe
                                    ? x.proposalMine(date(proposal.leavesOn))
                                    : x.proposalBy(proposal.by, date(proposal.leavesOn))}
                            </p>
                        </CardContent>
                    )}
                    {open && proposal && !proposal.byMe && (
                        <form
                            onSubmit={(event) => {
                                event.preventDefault();
                                router.post(
                                    '/settings/vertrek/bevestiging',
                                    { bewaarplicht },
                                    { preserveScroll: true },
                                );
                            }}
                        >
                            <CardContent className="mt-4">
                                <FieldGroup>
                                    {bewaarplichtField}
                                    <FieldError>
                                        {errors.leaves_on && validationMessage(t, errors.leaves_on)}
                                    </FieldError>
                                </FieldGroup>
                            </CardContent>
                            <CardFooter className="mt-6">
                                <Button type="submit" variant="destructive">
                                    {x.confirmButton}
                                </Button>
                            </CardFooter>
                        </form>
                    )}
                    {open && !proposal && (
                        <form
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
                                    {bewaarplichtField}
                                </FieldGroup>
                            </CardContent>
                            <CardFooter className="mt-6">
                                <Button type="submit" variant="destructive">
                                    {leaving.leavesOn ? x.moveButton : t.exportAndLeave.leaveButton}
                                </Button>
                            </CardFooter>
                        </form>
                    )}
                    {open && (leaving.leavesOn || proposal) && (
                        <CardFooter className={proposal?.byMe ? 'mt-6' : undefined}>
                            <Button
                                variant="outline"
                                onClick={() => router.delete('/settings/vertrek', { preserveScroll: true })}
                            >
                                {x.withdrawButton}
                            </Button>
                        </CardFooter>
                    )}
                </Card>
            </div>
        </SettingsLayout>
    );
}
