// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router, usePage } from '@inertiajs/react';
import { InfoIcon } from 'lucide-react';
import { useRef, useState } from 'react';

import { DatePicker } from '@/components/DatePicker';
import { SettingsLayout } from '@/components/settings-layout';
import { Button } from '@/components/ui/button';
import { Field, FieldError, FieldGroup, FieldLabel, FieldLegend, FieldSet } from '@/components/ui/field';
import { RadioGroup, RadioGroupItem } from '@/components/ui/radio-group';
import { Separator } from '@/components/ui/separator';
import { Switch } from '@/components/ui/switch';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip';
import { useFormat, useMessages, validationMessage } from '@/lang';
import type { Messages } from '@/lang/nl';

type Status = keyof Messages['btw']['statuses'];

interface Switches {
    vpbPlichtig: boolean;
    voorraad: boolean;
    boekverkoop: boolean;
}

type Props = {
    statuses: { ingangsdatum: string; status: Status }[];
    switches: Switches;
    canEdit: boolean;
    errors: Partial<Record<'ingangsdatum' | 'status', string>>;
};

const btw = '/settings/btw';
const switchFields = { vpbPlichtig: 'vpb_plichtig', voorraad: 'voorraad', boekverkoop: 'boekverkoop' } as const;

// The settings section Btw en vpb: the btw status per ingangsdatum, and the switches that show the
// vpb, voorraad and boekverkoop accounts. Only the penningmeester changes them.
export default function Btw() {
    const t = useMessages();
    const { statuses, switches, canEdit, errors } = usePage<Props>().props;
    const format = useFormat();
    const form = useRef<HTMLFormElement>(null);
    const [status, setStatus] = useState<Status>(statuses[0]?.status ?? 'btw_plichtig');
    const sections = t.settings.vereniging.sections;

    const saveSwitch = (key: keyof Switches, on: boolean) => {
        const next = { ...switches, [key]: on };
        router.put(
            btw,
            Object.fromEntries(Object.entries(switchFields).map(([from, to]) => [to, next[from as keyof Switches]])),
            { preserveScroll: true },
        );
    };

    return (
        <SettingsLayout
            title={t.settings.vereniging.title}
            sections={[
                { href: '/settings/users', label: sections.gebruikers },
                { href: '/settings/kostenplaatsen', label: sections.kostenplaatsen },
                { href: btw, label: sections.btw },
            ]}
            current={btw}
        >
            <section aria-labelledby="btw-status" className="flex flex-col gap-4">
                <h3 id="btw-status" className="font-medium">
                    {t.btw.status}
                </h3>
                <div className="overflow-x-auto rounded-lg border">
                    <Table>
                        <TableCaption className="sr-only">{t.btw.history}</TableCaption>
                        <TableHeader className="bg-muted">
                            <TableRow>
                                <TableHead scope="col">{t.btw.ingangsdatum}</TableHead>
                                <TableHead scope="col">{t.btw.status}</TableHead>
                            </TableRow>
                        </TableHeader>
                        <TableBody>
                            {statuses.length === 0 ? (
                                <TableRow>
                                    <TableCell className="text-muted-foreground">-</TableCell>
                                    <TableCell>{t.btw.none}</TableCell>
                                </TableRow>
                            ) : (
                                statuses.map((row) => (
                                    <TableRow key={row.ingangsdatum}>
                                        <TableCell>{format.date(row.ingangsdatum)}</TableCell>
                                        <TableCell>{t.btw.statuses[row.status]}</TableCell>
                                    </TableRow>
                                ))
                            )}
                        </TableBody>
                    </Table>
                </div>
                {canEdit && (
                    <form
                        ref={form}
                        onSubmit={(event) => {
                            event.preventDefault();
                            const date =
                                form.current?.querySelector<HTMLInputElement>('input[name="ingangsdatum"]')?.value;
                            router.post(
                                `${btw}/status`,
                                { ingangsdatum: date ?? '', status },
                                { preserveScroll: true },
                            );
                        }}
                    >
                        <FieldGroup>
                            <DatePicker
                                name="ingangsdatum"
                                label={t.btw.ingangsdatum}
                                error={errors.ingangsdatum && validationMessage(t, errors.ingangsdatum)}
                            />
                            <FieldSet data-invalid={errors.status ? true : undefined}>
                                <FieldLegend variant="label">{t.btw.status}</FieldLegend>
                                <RadioGroup value={status} onValueChange={(value) => setStatus(value as Status)}>
                                    {(Object.keys(t.btw.statuses) as Status[]).map((key) => (
                                        <Field key={key} orientation="horizontal">
                                            <RadioGroupItem value={key} id={`btw-${key}`} />
                                            <div className="flex items-center gap-1">
                                                <FieldLabel htmlFor={`btw-${key}`} className="font-normal">
                                                    {t.btw.statuses[key]}
                                                </FieldLabel>
                                                {key === 'kor' && <Hint text={t.btw.korWhy} />}
                                            </div>
                                        </Field>
                                    ))}
                                </RadioGroup>
                                <FieldError>{errors.status && validationMessage(t, errors.status)}</FieldError>
                            </FieldSet>
                            <Button type="submit" className="self-start">
                                {t.btw.change}
                            </Button>
                        </FieldGroup>
                    </form>
                )}
            </section>
            <Separator />
            <FieldSet>
                <FieldLegend>{t.btw.switches}</FieldLegend>
                <FieldGroup>
                    {(Object.keys(switchFields) as (keyof Switches)[]).map((key) => (
                        <Field key={key} orientation="horizontal">
                            <Switch
                                id={`switch-${key}`}
                                checked={switches[key]}
                                disabled={!canEdit}
                                onCheckedChange={(on) => saveSwitch(key, on)}
                            />
                            <div className="flex items-center gap-1">
                                <FieldLabel htmlFor={`switch-${key}`} className="font-normal">
                                    {t.btw[key]}
                                </FieldLabel>
                                {key === 'vpbPlichtig' && <Hint text={t.btw.vpbWhy} />}
                            </div>
                        </Field>
                    ))}
                </FieldGroup>
            </FieldSet>
        </SettingsLayout>
    );
}

/** An info icon whose explanation shows in a tooltip. */
function Hint({ text }: { text: string }) {
    return (
        <Tooltip>
            <TooltipTrigger render={<Button type="button" variant="ghost" size="icon-xs" aria-label={text} />}>
                <InfoIcon />
            </TooltipTrigger>
            <TooltipContent className="max-w-64">{text}</TooltipContent>
        </Tooltip>
    );
}
