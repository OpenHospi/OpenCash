// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router, usePage } from '@inertiajs/react';
import { InfoIcon } from 'lucide-react';
import { useRef, useState } from 'react';

import { DatePicker } from '@/components/DatePicker';
import { FormDialog } from '@/components/form-dialog';
import { SettingsLayout } from '@/components/settings-layout';
import { useVerenigingSections } from '@/lib/settings-sections';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Field, FieldError, FieldGroup, FieldLabel, FieldLegend, FieldSet } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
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

/** A btw tijdvak, with the date the penningmeester marked it as aangegeven. */
interface Tijdvak {
    from: string;
    to: string;
    /** The mark; `on` is null for a tijdvak filed elsewhere on an unknown date. */
    aangifte: { id: number; on: string | null; elsewhere: boolean } | null;
}

type Props = {
    statuses: { ingangsdatum: string; status: Status }[];
    tijdvakken: Tijdvak[];
    switches: Switches;
    /** The btw-id, shown once the vereniging is or was an ondernemer for the btw, KOR included. */
    btwId: string | null;
    /** The optional omzetbelastingnummer, shown beside the btw-id. */
    omzetbelastingnummer: string | null;
    ondernemer: boolean;
    canEdit: boolean;
    errors: Partial<
        Record<'ingangsdatum' | 'status' | 'tijdvak' | 'aangegeven_on' | 'btw_id' | 'omzetbelastingnummer', string>
    >;
};

const btw = '/settings/btw';
const switchFields = { vpbPlichtig: 'vpb_plichtig', voorraad: 'voorraad', boekverkoop: 'boekverkoop' } as const;

// The settings section Btw en vpb: the btw status per ingangsdatum, the btw-id with what VIES said of
// it, the omzetbelastingnummer, and the switches that show the vpb, voorraad and boekverkoop accounts.
// Only the penningmeester changes them.
export default function Btw({
    statuses,
    tijdvakken,
    switches,
    btwId,
    omzetbelastingnummer,
    ondernemer,
    canEdit,
    errors,
}: Props) {
    const t = useMessages();
    const format = useFormat();
    const form = useRef<HTMLFormElement>(null);
    const [status, setStatus] = useState<Status>(statuses[0]?.status ?? 'niet_btw_plichtig');
    const sections = useVerenigingSections();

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
                                    <TableCell>{t.btw.fromStart}</TableCell>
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
            {ondernemer && (
                <>
                    <Separator />
                    <ViesAnswer />
                    <NumberField
                        name="btw_id"
                        label={t.btw.btwId}
                        save={t.btw.btwIdSave}
                        placeholder="NL123456789B01"
                        value={btwId}
                        canEdit={canEdit}
                        error={errors.btw_id}
                    />
                    <NumberField
                        name="omzetbelastingnummer"
                        label={t.btw.omzetbelastingnummer}
                        save={t.btw.omzetbelastingnummerSave}
                        placeholder="123456782B01"
                        value={omzetbelastingnummer}
                        canEdit={canEdit}
                        error={errors.omzetbelastingnummer}
                    />
                </>
            )}
            {tijdvakken.length > 0 && (
                <>
                    <Separator />
                    <Aangiften tijdvakken={tijdvakken} canEdit={canEdit} errors={errors} />
                </>
            )}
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

/** What VIES said of the btw-id just saved: a warning when it does not know it or cannot answer. */
function ViesAnswer() {
    const t = useMessages();
    const answer = usePage().flash.vies;
    if (answer !== 'invalid' && answer !== 'unreachable') {
        return null;
    }

    return (
        <Alert variant="destructive">
            <AlertDescription>{t.btw.vies[answer]}</AlertDescription>
        </Alert>
    );
}

/** A tax number the penningmeester enters or removes: the btw-id or the omzetbelastingnummer. */
function NumberField({
    name,
    label,
    save,
    placeholder,
    value: stored,
    canEdit,
    error,
}: {
    name: 'btw_id' | 'omzetbelastingnummer';
    label: string;
    save: string;
    placeholder: string;
    value: string | null;
    canEdit: boolean;
    error?: string;
}) {
    const t = useMessages();
    const [value, setValue] = useState(stored ?? '');
    const id = name.replace('_', '-');

    if (!canEdit) {
        return (
            <section aria-labelledby={id} className="flex flex-col gap-2">
                <h3 id={id} className="font-medium">
                    {label}
                </h3>
                <p className="text-sm tabular-nums">{stored ?? '–'}</p>
            </section>
        );
    }

    return (
        <form
            className="flex flex-col gap-4"
            onSubmit={(event) => {
                event.preventDefault();
                router.put(`${btw}/${id}`, { [name]: value }, { preserveScroll: true });
            }}
        >
            <Field data-invalid={error ? true : undefined} className="max-w-64">
                <FieldLabel htmlFor={id}>{label}</FieldLabel>
                <Input
                    id={id}
                    value={value}
                    autoComplete="off"
                    spellCheck={false}
                    placeholder={placeholder}
                    className="tabular-nums"
                    aria-invalid={error ? true : undefined}
                    onChange={(event) => setValue(event.currentTarget.value)}
                />
                <FieldError>{error && validationMessage(t, error)}</FieldError>
            </Field>
            <Button type="submit" className="self-start">
                {save}
            </Button>
        </form>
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

/** The btw tijdvakken, the latest first, each marked as aangegeven or not; only the penningmeester marks them. */
function Aangiften({
    tijdvakken,
    canEdit,
    errors,
}: {
    tijdvakken: Tijdvak[];
    canEdit: boolean;
    errors: Props['errors'];
}) {
    const t = useMessages();
    const { date } = useFormat();

    return (
        <section aria-labelledby="btw-aangiften" className="flex flex-col gap-4">
            <div className="flex items-center gap-1">
                <h3 id="btw-aangiften" className="font-medium">
                    {t.btw.aangiften}
                </h3>
                <Hint text={t.btw.aangiftenWhy} />
            </div>
            {errors.tijdvak && <p className="text-sm text-destructive">{validationMessage(t, errors.tijdvak)}</p>}
            <div className="overflow-x-auto rounded-lg border">
                <Table>
                    <TableCaption className="sr-only">{t.btw.aangiften}</TableCaption>
                    <TableHeader className="bg-muted">
                        <TableRow>
                            <TableHead scope="col">{t.btw.tijdvak}</TableHead>
                            <TableHead scope="col" className="hidden sm:table-cell">
                                {t.btw.aangegevenOn}
                            </TableHead>
                            {canEdit && (
                                <TableHead scope="col">
                                    <span className="sr-only">{t.common.actions}</span>
                                </TableHead>
                            )}
                        </TableRow>
                    </TableHeader>
                    <TableBody>
                        {tijdvakken.map((tijdvak) => {
                            const label = `${date(tijdvak.from)} – ${date(tijdvak.to)}`;
                            const aangifte = tijdvak.aangifte;
                            const on =
                                aangifte === null
                                    ? t.btw.notAangegeven
                                    : aangifte.on === null
                                      ? t.btw.elsewhereUnknown
                                      : aangifte.elsewhere
                                        ? t.btw.elsewhere(date(aangifte.on))
                                        : date(aangifte.on);
                            return (
                                <TableRow key={tijdvak.from}>
                                    <TableHead scope="row" className="font-normal whitespace-normal tabular-nums">
                                        {label}
                                        <span className="block text-xs text-muted-foreground sm:hidden">{on}</span>
                                    </TableHead>
                                    <TableCell className="hidden tabular-nums sm:table-cell">{on}</TableCell>
                                    {canEdit && (
                                        <TableCell className="text-right">
                                            {tijdvak.aangifte ? (
                                                <Button
                                                    variant="outline"
                                                    size="sm"
                                                    aria-label={t.btw.unmarkFor(label)}
                                                    onClick={() =>
                                                        tijdvak.aangifte &&
                                                        router.delete(`${btw}/aangiften/${tijdvak.aangifte.id}`, {
                                                            preserveScroll: true,
                                                        })
                                                    }
                                                >
                                                    {t.btw.unmark}
                                                </Button>
                                            ) : (
                                                <MarkDialog tijdvak={tijdvak} label={label} errors={errors} />
                                            )}
                                        </TableCell>
                                    )}
                                </TableRow>
                            );
                        })}
                    </TableBody>
                </Table>
            </div>
        </section>
    );
}

/** Asks the date of the aangifte and marks the tijdvak as aangegeven. */
function MarkDialog({ tijdvak, label, errors }: { tijdvak: Tijdvak; label: string; errors: Props['errors'] }) {
    const t = useMessages();
    const fields = useRef<HTMLDivElement>(null);
    const [open, setOpen] = useState(false);

    return (
        <FormDialog
            open={open}
            onOpenChange={setOpen}
            trigger={
                <Button variant="outline" size="sm" aria-label={t.btw.markFor(label)}>
                    {t.btw.markShort}
                </Button>
            }
            title={t.btw.markFor(label)}
            submit={t.btw.mark}
            onSubmit={() => {
                const on = fields.current?.querySelector<HTMLInputElement>('input[name="aangegeven_on"]')?.value;
                router.post(
                    `${btw}/aangiften`,
                    { tijdvak: tijdvak.from, aangegeven_on: on ?? '' },
                    { preserveScroll: true, onSuccess: () => setOpen(false) },
                );
            }}
        >
            <div ref={fields}>
                <DatePicker
                    name="aangegeven_on"
                    label={t.btw.aangegevenOn}
                    error={errors.aangegeven_on && validationMessage(t, errors.aangegeven_on)}
                />
            </div>
        </FormDialog>
    );
}
