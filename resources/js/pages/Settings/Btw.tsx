// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router, usePage } from '@inertiajs/react';
import { cn } from 'cn';
import { useRef, useState } from 'react';

import { DatePicker } from '@/components/DatePicker';
import { FormDialog } from '@/components/form-dialog';
import { Hint } from '@/components/hint';
import { SettingsLayout, SettingsSection } from '@/components/settings-layout';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import {
    Card,
    CardAction,
    CardContent,
    CardDescription,
    CardFooter,
    CardHeader,
    CardTitle,
} from '@/components/ui/card';
import { Field, FieldError, FieldGroup, FieldLabel, FieldLegend, FieldSet } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { RadioGroup, RadioGroupItem } from '@/components/ui/radio-group';
import { Switch } from '@/components/ui/switch';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useFormat, useMessages, validationMessage } from '@/lang';
import type { Messages } from '@/lang/nl';
import { useForm } from '@/lib/form';
import { useVerenigingSections } from '@/lib/settings-sections';

type Status = keyof Messages['btw']['statuses'];

interface Switches {
    vpbPlichtig: boolean;
    voorraad: boolean;
    boekverkoop: boolean;
}

type Props = {
    /** The btw status per ingangsdatum, the latest first. */
    statuses: { ingangsdatum: string; status: Status }[];
    switches: Switches;
    /** The btw-id, shown once the vereniging is or was an ondernemer for the btw, KOR included. */
    btwId: string | null;
    /** The optional omzetbelastingnummer, shown beside the btw-id. */
    omzetbelastingnummer: string | null;
    ondernemer: boolean;
    canEdit: boolean;
    errors: Partial<Record<'ingangsdatum' | 'status', string>>;
};

const btw = '/settings/btw';
const switchFields = { vpbPlichtig: 'vpb_plichtig', voorraad: 'voorraad', boekverkoop: 'boekverkoop' } as const;

// The settings section Btw en vpb: the btw status with its history, the btw-id with what VIES said of
// it and the omzetbelastingnummer, and the switches that show the vpb, voorraad and boekverkoop
// accounts. A vereniging that never was an ondernemer for the btw sees its status and the vpb switch
// only. Only the penningmeester changes them.
export default function Btw({ statuses, switches, btwId, omzetbelastingnummer, ondernemer, canEdit, errors }: Props) {
    const t = useMessages();
    const { date } = useFormat();
    const sections = useVerenigingSections();
    const today = new Date().toISOString().slice(0, 10);
    const current = statuses
        .filter((row) => row.ingangsdatum <= today)
        .reduce<Props['statuses'][number] | undefined>(
            (latest, row) => (latest && latest.ingangsdatum > row.ingangsdatum ? latest : row),
            undefined,
        );
    const shown = (Object.keys(switchFields) as (keyof Switches)[]).filter(
        (key) => ondernemer || key === 'vpbPlichtig',
    );

    const saveSwitch = (key: keyof Switches, on: boolean) => {
        const next = { ...switches, [key]: on };
        router.put(
            btw,
            Object.fromEntries(Object.entries(switchFields).map(([from, to]) => [to, next[from as keyof Switches]])),
            { preserveScroll: true },
        );
    };

    return (
        <SettingsLayout title={t.settings.vereniging.title} sections={sections} current={btw}>
            <SettingsSection id="btw-status" title={t.btw.status} hint={<Hint text={t.btw.korWhy} />}>
                <Card>
                    <CardHeader>
                        <CardTitle>{current ? t.btw.statuses[current.status] : t.btw.none}</CardTitle>
                        <CardDescription>
                            {current ? t.btw.since(date(current.ingangsdatum)) : t.btw.fromStart}
                        </CardDescription>
                        {canEdit && (
                            <CardAction>
                                <StatusDialog errors={errors} />
                            </CardAction>
                        )}
                    </CardHeader>
                    {statuses.length > 1 && (
                        <CardContent>
                            <Table>
                                <TableCaption className="sr-only">{t.btw.history}</TableCaption>
                                <TableHeader>
                                    <TableRow>
                                        <TableHead scope="col">{t.btw.ingangsdatum}</TableHead>
                                        <TableHead scope="col">{t.btw.status}</TableHead>
                                    </TableRow>
                                </TableHeader>
                                <TableBody>
                                    {statuses.map((row) => (
                                        <TableRow key={row.ingangsdatum}>
                                            <TableCell className="tabular-nums">{date(row.ingangsdatum)}</TableCell>
                                            <TableCell>{t.btw.statuses[row.status]}</TableCell>
                                        </TableRow>
                                    ))}
                                </TableBody>
                            </Table>
                        </CardContent>
                    )}
                </Card>
            </SettingsSection>
            {ondernemer && (
                <SettingsSection id="btw-nummers" title={t.btw.numbers}>
                    <Numbers btwId={btwId} omzetbelastingnummer={omzetbelastingnummer} canEdit={canEdit} />
                </SettingsSection>
            )}
            <SettingsSection id="btw-rekeningen" title={t.btw.switches}>
                <Card className="gap-0 py-0">
                    <CardContent className="px-0">
                        {shown.map((key, index) => (
                            <Field
                                key={key}
                                orientation="horizontal"
                                className={cn('justify-between px-6 py-4', index > 0 && 'border-t')}
                            >
                                <div className="flex items-center gap-1">
                                    <FieldLabel htmlFor={`switch-${key}`} className="font-normal">
                                        {t.btw[key]}
                                    </FieldLabel>
                                    {key === 'vpbPlichtig' && <Hint text={t.btw.vpbWhy} />}
                                </div>
                                <Switch
                                    id={`switch-${key}`}
                                    checked={switches[key]}
                                    disabled={!canEdit}
                                    onCheckedChange={(on) => saveSwitch(key, on)}
                                />
                            </Field>
                        ))}
                    </CardContent>
                </Card>
            </SettingsSection>
        </SettingsLayout>
    );
}

/** Records a btw status from an ingangsdatum on, in a dialog; nothing is picked beforehand. */
function StatusDialog({ errors }: { errors: Props['errors'] }) {
    const t = useMessages();
    const fields = useRef<HTMLDivElement>(null);
    const [open, setOpen] = useState(false);
    const [status, setStatus] = useState<Status | null>(null);

    return (
        <FormDialog
            open={open}
            onOpenChange={(next) => {
                setOpen(next);
                if (next) setStatus(null);
            }}
            trigger={<Button variant="outline">{t.btw.changeShort}</Button>}
            title={t.btw.status}
            submit={t.btw.change}
            onSubmit={() => {
                const on = fields.current?.querySelector<HTMLInputElement>('input[name="ingangsdatum"]')?.value;
                router.post(
                    `${btw}/status`,
                    { ingangsdatum: on ?? '', status: status ?? '' },
                    { preserveScroll: true, onSuccess: () => setOpen(false) },
                );
            }}
        >
            <div ref={fields} className="flex flex-col gap-6">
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
                                <FieldLabel htmlFor={`btw-${key}`} className="font-normal">
                                    {t.btw.statuses[key]}
                                </FieldLabel>
                            </Field>
                        ))}
                    </RadioGroup>
                    <FieldError>{errors.status && validationMessage(t, errors.status)}</FieldError>
                </FieldSet>
            </div>
        </FormDialog>
    );
}

/** The btw-id and the omzetbelastingnummer in one form; an empty field removes the number. */
function Numbers({
    btwId,
    omzetbelastingnummer,
    canEdit,
}: {
    btwId: string | null;
    omzetbelastingnummer: string | null;
    canEdit: boolean;
}) {
    const t = useMessages();
    const vies = usePage().flash.vies;
    const form = useForm({ btw_id: btwId ?? '', omzetbelastingnummer: omzetbelastingnummer ?? '' });
    const error = (field: 'btw_id' | 'omzetbelastingnummer') =>
        form.errors[field] && validationMessage(t, form.errors[field]);
    const fields = [
        { name: 'btw_id', id: 'btw-id', label: t.btw.btwId },
        { name: 'omzetbelastingnummer', id: 'omzetbelastingnummer', label: t.btw.omzetbelastingnummer },
    ] as const;

    if (!canEdit) {
        return (
            <Card>
                <CardContent>
                    <dl className="grid gap-x-6 gap-y-3 sm:grid-cols-[max-content_1fr]">
                        {fields.map((field) => (
                            <div key={field.name} className="contents">
                                <dt className="text-muted-foreground">{field.label}</dt>
                                <dd className="tabular-nums">
                                    {(field.name === 'btw_id' ? btwId : omzetbelastingnummer) ?? '–'}
                                </dd>
                            </div>
                        ))}
                    </dl>
                </CardContent>
            </Card>
        );
    }

    return (
        <Card>
            <form
                className="contents"
                onSubmit={(event) => {
                    event.preventDefault();
                    form.transform((data) => ({
                        btw_id: data.btw_id.trim() || null,
                        omzetbelastingnummer: data.omzetbelastingnummer.trim() || null,
                    }));
                    form.put(`${btw}/nummers`, { preserveScroll: true, onSuccess: () => form.setDefaults() });
                }}
            >
                <CardContent className="flex flex-col gap-6">
                    {(vies === 'invalid' || vies === 'unreachable') && (
                        <Alert variant="destructive">
                            <AlertDescription>{t.btw.vies[vies]}</AlertDescription>
                        </Alert>
                    )}
                    <FieldGroup>
                        {fields.map((field) => (
                            <Field key={field.name} data-invalid={form.errors[field.name] ? true : undefined}>
                                <FieldLabel htmlFor={field.id}>{field.label}</FieldLabel>
                                <Input
                                    id={field.id}
                                    value={form.data[field.name]}
                                    autoComplete="off"
                                    spellCheck={false}
                                    className="max-w-64 tabular-nums"
                                    aria-invalid={form.errors[field.name] ? true : undefined}
                                    onChange={(event) => form.setData(field.name, event.currentTarget.value)}
                                />
                                <FieldError>{error(field.name)}</FieldError>
                            </Field>
                        ))}
                    </FieldGroup>
                </CardContent>
                <CardFooter className="justify-end border-t">
                    <Button type="submit" disabled={!form.isDirty || form.processing}>
                        {t.common.save}
                    </Button>
                </CardFooter>
            </form>
        </Card>
    );
}
