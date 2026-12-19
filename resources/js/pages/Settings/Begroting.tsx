// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router, usePage } from '@inertiajs/react';
import { CalendarCheckIcon, InfoIcon, PlusIcon } from 'lucide-react';
import { type FormEvent, useId, useRef, useState } from 'react';

import { AmountInput } from '@/components/AmountInput';
import { BoekjaarSelect, type Boekjaren } from '@/components/boekjaar-select';
import { VersionSelect } from '@/components/budget-report';
import { DatePicker } from '@/components/DatePicker';
import { FormDialog } from '@/components/form-dialog';
import { SettingsLayout } from '@/components/settings-layout';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Empty, EmptyHeader, EmptyTitle } from '@/components/ui/empty';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { InputGroup, InputGroupAddon, InputGroupInput } from '@/components/ui/input-group';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip';
import { useFormat, useMessages, validationMessage } from '@/lang';
import { useVerenigingSections } from '@/lib/settings-sections';

const SETTINGS = '/settings/begroting';

interface Version {
    id: number;
    name: string;
    /** The day the ALV adopted it; null while it is voorlopig. */
    adoptedOn: string | null;
}

interface Props {
    canViewUsers: boolean;
    boekjaren: Boekjaren;
    versions: Version[];
    /** The id of the version shown; null while the boekjaar has no begroting. */
    shown: number | null;
    /** The begrote baten and lasten per kostenplaats in the version shown, and the saldo the server computed. */
    kostenplaatsen: {
        id: number;
        number: string;
        name: string;
        active: boolean;
        baten: number;
        lasten: number;
        saldo: number;
    }[];
    /** The planned toevoeging and onttrekking per reserve in the version shown; the algemene reserve takes what is left. */
    reserves: { id: number; number: string; name: string; toevoeging: number; onttrekking: number }[];
    /** The begrote lasten for Onvoorzien, which belong to no kostenplaats. */
    onvoorzien: number;
    canConfigure: boolean;
    /** The share of its begrote lasten at which a kostenplaats gets a warning. */
    warningPercent: number;
    /** The floor of the algemene reserve in cents, below which the balans warns; null without one. */
    bufferFloor: number | null;
    /** The version shown is voorlopig and the user is the penningmeester. */
    editable: boolean;
    /** A new version may start: the boekjaar has none, or the ALV adopted the latest. */
    canAdd: boolean;
}

/** The begroting of a boekjaar per kostenplaats, one version at a time (docs/ARCHITECTURE.md 4.5). */
export default function Begroting({
    canViewUsers,
    boekjaren,
    versions,
    shown,
    kostenplaatsen,
    reserves,
    onvoorzien,
    canConfigure,
    warningPercent,
    bufferFloor,
    editable,
    canAdd,
}: Props) {
    const t = useMessages();
    const b = t.begroting;
    const { date, money } = useFormat();
    const { errors } = usePage().props;
    const sections = useVerenigingSections(canViewUsers);
    const version = versions.find((item) => item.id === shown);
    const error = errors.kostenplaatsen ?? errors.reserves ?? errors.begroting;
    const amount = (name: string, label: string, cents: number) =>
        editable ? (
            <AmountInput name={name} label={label} labelClassName="sr-only" defaultCents={cents} required />
        ) : (
            money(cents)
        );

    const save = (event: FormEvent<HTMLFormElement>) => {
        event.preventDefault();
        if (!version) {
            return;
        }
        const data = new FormData(event.currentTarget);
        const cents = (key: string) => Number(data.get(key) ?? 0);
        const baten: Record<string, number> = {};
        const lasten: Record<string, number> = {};
        for (const kostenplaats of kostenplaatsen) {
            baten[kostenplaats.id] = cents(`baten[${kostenplaats.id}]`);
            lasten[kostenplaats.id] = cents(`lasten[${kostenplaats.id}]`);
        }
        const toevoegingen: Record<string, number> = {};
        const onttrekkingen: Record<string, number> = {};
        for (const reserve of reserves) {
            toevoegingen[reserve.id] = cents(`toevoegingen[${reserve.id}]`);
            onttrekkingen[reserve.id] = cents(`onttrekkingen[${reserve.id}]`);
        }
        router.put(
            `/begrotingen/${version.id}`,
            { baten, lasten, onvoorzien: cents('onvoorzien'), toevoegingen, onttrekkingen },
            { preserveScroll: true },
        );
    };

    return (
        <SettingsLayout
            title={t.settings.vereniging.title}
            sections={sections}
            current={SETTINGS}
            action={canAdd && <NewVersion boekjaar={boekjaren.shown} first={versions.length === 0} />}
            wide
        >
            <div className="flex flex-col gap-6">
                <div className="flex flex-wrap items-end gap-2">
                    <BoekjaarSelect boekjaren={boekjaren} href={SETTINGS} />
                    {version && (
                        <VersionSelect
                            versions={versions.map((item) => ({ ...item, key: String(item.id) }))}
                            value={String(version.id)}
                            onChange={(versie) => router.get(SETTINGS, { boekjaar: boekjaren.shown, versie })}
                        />
                    )}
                    {version?.adoptedOn && <Badge variant="secondary">{b.adoptedOn(date(version.adoptedOn))}</Badge>}
                    {editable && version && <Adopt version={version.id} />}
                </div>
                {error && (
                    <Alert variant="destructive">
                        <AlertDescription>{validationMessage(t, error)}</AlertDescription>
                    </Alert>
                )}
                {version ? (
                    <form key={version.id} onSubmit={save} className="flex flex-col gap-6">
                        <div className="overflow-x-auto rounded-lg border">
                            <Table>
                                <TableCaption className="sr-only">
                                    {b.form(boekjaren.list.find((item) => item.id === boekjaren.shown)?.label ?? '')}
                                </TableCaption>
                                <TableHeader className="bg-muted">
                                    <TableRow>
                                        <TableHead scope="col">{t.common.kostenplaats}</TableHead>
                                        <TableHead scope="col" className="w-44 text-right">
                                            {b.begroteBaten}
                                        </TableHead>
                                        <TableHead scope="col" className="w-44 text-right">
                                            {b.begroteLasten}
                                        </TableHead>
                                        <TableHead scope="col" className="w-36 text-right">
                                            {b.saldo}
                                        </TableHead>
                                    </TableRow>
                                </TableHeader>
                                <TableBody>
                                    {kostenplaatsen.map((kostenplaats) => (
                                        <TableRow key={kostenplaats.id}>
                                            <TableHead scope="row" className="font-normal whitespace-normal">
                                                <span className="text-muted-foreground tabular-nums">
                                                    {kostenplaats.number}
                                                </span>{' '}
                                                {kostenplaats.name}
                                                {!kostenplaats.active && (
                                                    <Badge variant="outline" className="ml-2">
                                                        {t.kostenplaatsen.inactive}
                                                    </Badge>
                                                )}
                                            </TableHead>
                                            <TableCell className="text-right tabular-nums">
                                                {amount(
                                                    `baten[${kostenplaats.id}]`,
                                                    b.batenFor(kostenplaats.name),
                                                    kostenplaats.baten,
                                                )}
                                            </TableCell>
                                            <TableCell className="text-right tabular-nums">
                                                {amount(
                                                    `lasten[${kostenplaats.id}]`,
                                                    b.lastenFor(kostenplaats.name),
                                                    kostenplaats.lasten,
                                                )}
                                            </TableCell>
                                            <TableCell className="text-right tabular-nums">
                                                {money(kostenplaats.saldo)}
                                            </TableCell>
                                        </TableRow>
                                    ))}
                                    <TableRow>
                                        <TableHead scope="row" className="font-normal">
                                            {b.onvoorzien}
                                        </TableHead>
                                        <TableCell />
                                        <TableCell className="text-right tabular-nums">
                                            {amount('onvoorzien', b.lastenFor(b.onvoorzien), onvoorzien)}
                                        </TableCell>
                                        <TableCell />
                                    </TableRow>
                                </TableBody>
                            </Table>
                        </div>
                        {reserves.length > 0 && (
                            <div className="overflow-x-auto rounded-lg border">
                                <Table>
                                    <TableCaption className="sr-only">{b.reserveringen}</TableCaption>
                                    <TableHeader className="bg-muted">
                                        <TableRow>
                                            <TableHead scope="col">{b.reserve}</TableHead>
                                            <TableHead scope="col" className="w-44 min-w-36 text-right">
                                                {b.toevoeging}
                                            </TableHead>
                                            <TableHead scope="col" className="w-44 min-w-36 text-right">
                                                {b.onttrekking}
                                            </TableHead>
                                        </TableRow>
                                    </TableHeader>
                                    <TableBody>
                                        {reserves.map((reserve) => (
                                            <TableRow key={reserve.id}>
                                                <TableHead scope="row" className="font-normal whitespace-normal">
                                                    <span className="text-muted-foreground tabular-nums">
                                                        {reserve.number}
                                                    </span>{' '}
                                                    {reserve.name}
                                                </TableHead>
                                                <TableCell className="text-right tabular-nums">
                                                    {amount(
                                                        `toevoegingen[${reserve.id}]`,
                                                        b.toevoegingFor(reserve.name),
                                                        reserve.toevoeging,
                                                    )}
                                                </TableCell>
                                                <TableCell className="text-right tabular-nums">
                                                    {amount(
                                                        `onttrekkingen[${reserve.id}]`,
                                                        b.onttrekkingFor(reserve.name),
                                                        reserve.onttrekking,
                                                    )}
                                                </TableCell>
                                            </TableRow>
                                        ))}
                                    </TableBody>
                                </Table>
                            </div>
                        )}
                        {editable && (
                            <Button type="submit" className="self-start">
                                {t.common.save}
                            </Button>
                        )}
                    </form>
                ) : (
                    <Empty className="border border-dashed">
                        <EmptyHeader>
                            <EmptyTitle>{b.none}</EmptyTitle>
                        </EmptyHeader>
                    </Empty>
                )}
                <Threshold percent={warningPercent} canConfigure={canConfigure} />
                <BufferFloor cents={bufferFloor} canConfigure={canConfigure} />
            </div>
        </SettingsLayout>
    );
}

/** Starts a version: the begroting, or a herbegroting as a copy of the version the ALV adopted. */
function NewVersion({ boekjaar, first }: { boekjaar: number; first: boolean }) {
    const t = useMessages();
    const b = t.begroting;
    const { errors } = usePage().props;
    const [open, setOpen] = useState(false);
    const [name, setName] = useState(first ? b.firstVersion : '');
    const fields = useRef<HTMLDivElement>(null);

    return (
        <FormDialog
            open={open}
            onOpenChange={setOpen}
            trigger={
                <Button>
                    <PlusIcon data-icon="inline-start" />
                    {b.newVersion}
                </Button>
            }
            title={b.newVersion}
            line={first ? undefined : b.newVersionLine}
            submit={t.common.save}
            onSubmit={() => {
                const adopted = fields.current?.querySelector<HTMLInputElement>('input[name="adopted_on"]')?.value;
                router.post(
                    '/begrotingen',
                    { boekjaar, name, adopted_on: adopted || null },
                    { onSuccess: () => setOpen(false) },
                );
            }}
        >
            <div ref={fields} className="contents">
                <Field data-invalid={errors.name ? true : undefined}>
                    <FieldLabel htmlFor="version-name">{t.common.name}</FieldLabel>
                    <Input
                        id="version-name"
                        value={name}
                        onChange={(event) => setName(event.target.value)}
                        maxLength={100}
                        required
                        aria-invalid={errors.name ? true : undefined}
                    />
                    <FieldError>{errors.name && validationMessage(t, errors.name)}</FieldError>
                </Field>
                <DatePicker name="adopted_on" label={b.decidedOn} />
            </div>
        </FormDialog>
    );
}

/** Records the day the ALV adopted the version; after it the version never changes. */
function Adopt({ version }: { version: number }) {
    const t = useMessages();
    const b = t.begroting;
    const { errors } = usePage().props;
    const [open, setOpen] = useState(false);
    const fields = useRef<HTMLDivElement>(null);

    return (
        <FormDialog
            open={open}
            onOpenChange={setOpen}
            trigger={
                <Button variant="outline">
                    <CalendarCheckIcon data-icon="inline-start" />
                    {b.adopt}
                </Button>
            }
            title={b.adoptTitle}
            line={b.adoptLine}
            submit={b.adopt}
            onSubmit={() => {
                const adopted = fields.current?.querySelector<HTMLInputElement>('input[name="adopted_on"]')?.value;
                router.put(
                    `/begrotingen/${version}/vaststelling`,
                    { adopted_on: adopted ?? '' },
                    { preserveScroll: true, onSuccess: () => setOpen(false) },
                );
            }}
        >
            <div ref={fields} className="contents">
                <DatePicker
                    name="adopted_on"
                    label={b.decidedOn}
                    error={errors.adopted_on && validationMessage(t, errors.adopted_on)}
                />
            </div>
        </FormDialog>
    );
}

/** The share of its begrote lasten at which a kostenplaats gets a warning; one for the whole vereniging. */
function Threshold({ percent, canConfigure }: { percent: number; canConfigure: boolean }) {
    const t = useMessages();
    const b = t.begroting;
    const { errors } = usePage().props;
    const [value, setValue] = useState(String(percent));
    const id = useId();
    const hint = (
        <Tooltip>
            <TooltipTrigger
                render={<Button type="button" variant="ghost" size="icon-sm" aria-label={b.warningPercentHint} />}
            >
                <InfoIcon />
            </TooltipTrigger>
            <TooltipContent>{b.warningPercentHint}</TooltipContent>
        </Tooltip>
    );

    if (!canConfigure) {
        return (
            <p className="flex items-center gap-1 text-sm">
                <span className="text-muted-foreground">{b.warningPercent}</span>
                <span className="tabular-nums">{percent}%</span>
                {hint}
            </p>
        );
    }

    return (
        <form
            className="flex flex-wrap items-end gap-2"
            onSubmit={(event) => {
                event.preventDefault();
                router.put(`${SETTINGS}/drempel`, { percent: Number(value) }, { preserveScroll: true });
            }}
        >
            <Field data-invalid={errors.percent ? true : undefined} className="w-auto">
                <div className="flex items-center gap-1">
                    <FieldLabel htmlFor={id}>{b.warningPercent}</FieldLabel>
                    {hint}
                </div>
                <InputGroup className="max-w-28">
                    <InputGroupInput
                        id={id}
                        inputMode="numeric"
                        value={value}
                        onChange={(event) => setValue(event.target.value)}
                        required
                        aria-invalid={errors.percent ? true : undefined}
                        className="text-right tabular-nums"
                    />
                    <InputGroupAddon align="inline-end">%</InputGroupAddon>
                </InputGroup>
                <FieldError>{errors.percent && validationMessage(t, errors.percent)}</FieldError>
            </Field>
            <Button type="submit" variant="outline">
                {t.common.save}
            </Button>
        </form>
    );
}

/** The floor of the algemene reserve, below which the balans warns; empty clears it. */
function BufferFloor({ cents, canConfigure }: { cents: number | null; canConfigure: boolean }) {
    const t = useMessages();
    const b = t.begroting;
    const { money } = useFormat();
    const { errors } = usePage().props;
    const [value, setValue] = useState<number | null>(cents);

    if (!canConfigure) {
        return (
            <p className="flex items-center gap-1 text-sm">
                <span className="text-muted-foreground">{b.bufferFloor}</span>
                <span className="tabular-nums">{cents === null ? b.noBufferFloor : money(cents)}</span>
            </p>
        );
    }

    return (
        <form
            className="flex flex-wrap items-end gap-2"
            onSubmit={(event) => {
                event.preventDefault();
                router.put(`${SETTINGS}/buffer`, { cents: value }, { preserveScroll: true });
            }}
        >
            <div className="w-40">
                <AmountInput
                    label={b.bufferFloor}
                    defaultCents={cents ?? undefined}
                    onCents={setValue}
                    required={false}
                    error={errors.cents && validationMessage(t, errors.cents)}
                />
            </div>
            <Button type="submit" variant="outline">
                {t.common.save}
            </Button>
        </form>
    );
}
