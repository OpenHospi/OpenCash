// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router } from '@inertiajs/react';
import { TriangleAlertIcon, UploadIcon } from 'lucide-react';
import { useState } from 'react';

import { FormDialog } from '@/components/form-dialog';
import { type Numbered, NumberedSelect } from '@/components/numbered-select';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { useFormat, useMessages, validationMessage } from '@/lang';
import { useForm } from '@/lib/form';

const XAF = '/beginbalans/xaf';
/** The value of the choice for a new account in the account select. */
const NEW = 'new';

/** An account of the read-in files with what OpenCash proposes for it. */
interface Row {
    id: number;
    accId: string;
    name: string;
    balans: boolean;
    fileCode: string | null;
    /** The saldo the beginbalans opens it with, debit positive. */
    opening: number;
    account: number | null;
    rgsCode: string | null;
    /** The number a new account gets. */
    number: string | null;
}

/** A kostenplaats, project or btw code of the read-in files. */
interface Code {
    id: number;
    kind: 'cost' | 'project' | 'vat';
    code: string;
    description: string | null;
    /** The kostenplaats whose number the code is. */
    kostenplaats: number | null;
}

/** A read-in file: the last boekjaar closed elsewhere, or the current one up to the switch. */
export interface XafFile {
    kind: 'afgesloten' | 'lopend';
    fiscalYear: string;
    endsOn: string;
}

/** The switch: its files and date, and while it waits its mapping and what to map to. */
export interface Xaf {
    switchedOn: string;
    files: XafFile[];
    /** The result of the closed year that opens on the result of the year, credit positive. */
    result?: number;
    rows?: Row[];
    codes?: Code[];
    /** The vereniging files btw and the files have no btw codes. */
    noVatCodes?: boolean;
    /** The btw tijdvakken before the switch, which the vereniging filed from the package before. */
    filed?: { startsOn: string; endsOn: string }[];
    accounts?: (Numbered & { balans: boolean })[];
    rgsCodes?: string[];
    kostenplaatsen?: Numbered[];
    /** The active subkostenplaatsen per kostenplaats, or null while the layer is off. */
    subkostenplaatsen?: Record<string, Numbered[]> | null;
}

interface Choice {
    id: number;
    account: string;
    rgs_code: string;
    kostenplaats: string;
}

interface FiledChoice {
    starts_on: string;
    aangegeven_on: string;
}

interface CodeChoice {
    id: number;
    kostenplaats: string;
    subkostenplaats: string;
    btw_code: string;
}

/** The btw rubrieken an OpenCash btw code books in. */
const RUBRIEKEN = ['1a', '1b', '1c', '1d', '1e', '2a', '3a', '3b', '3c', '4a', '4b', '5b'] as const;

/**
 * Reads in the XAF of the last boekjaar closed elsewhere, of the current one up to the switch date,
 * or both.
 */
export function XafUpload() {
    const t = useMessages();
    const x = t.beginbalans.xaf;
    const [open, setOpen] = useState(false);
    const form = useForm<{ closed: File[]; current: File[]; switched_on: string }>({
        closed: [],
        current: [],
        switched_on: '',
    });
    const errors: Partial<Record<string, string>> = form.errors;
    // A year split over continuation files is several files; the error of any of them shows.
    const errorOf = (field: 'closed' | 'current') =>
        Object.entries(errors).find(([key]) => key === field || key.startsWith(`${field}.`))?.[1];
    const file = (field: 'closed' | 'current', label: string) => {
        const error = errorOf(field);
        return (
            <Field data-invalid={error ? true : undefined}>
                <FieldLabel htmlFor={`xaf-${field}`}>{label}</FieldLabel>
                <Input
                    id={`xaf-${field}`}
                    type="file"
                    multiple
                    accept=".xaf,.xml,application/xml,text/xml"
                    aria-invalid={error ? true : undefined}
                    onChange={(event) => form.setData(field, Array.from(event.currentTarget.files ?? []))}
                />
                <FieldError>{error && validationMessage(t, error)}</FieldError>
            </Field>
        );
    };

    return (
        <FormDialog
            open={open}
            onOpenChange={(next) => {
                setOpen(next);
                if (!next) form.reset();
            }}
            trigger={
                <Button variant="outline">
                    <UploadIcon data-icon="inline-start" />
                    {t.beginbalans.import}
                </Button>
            }
            title={t.beginbalans.import}
            submit={x.read}
            disabled={form.processing}
            onSubmit={() => form.post(XAF, { onSuccess: () => setOpen(false) })}
        >
            {file('current', x.currentFile)}
            <Field data-invalid={form.errors.switched_on ? true : undefined}>
                <FieldLabel htmlFor="xaf-switched-on">{x.switchedOn}</FieldLabel>
                <Input
                    id="xaf-switched-on"
                    type="date"
                    required={form.data.current.length > 0}
                    aria-invalid={form.errors.switched_on ? true : undefined}
                    value={form.data.switched_on}
                    onChange={(event) => form.setData('switched_on', event.currentTarget.value)}
                />
                <FieldError>{form.errors.switched_on && validationMessage(t, form.errors.switched_on)}</FieldError>
            </Field>
            {file('closed', x.closedFile)}
            {errors.files && <FieldError>{validationMessage(t, errors.files)}</FieldError>}
        </FormDialog>
    );
}

/**
 * Maps each account and code of the read-in files to OpenCash, then posts the beginbalans and keeps
 * the history.
 */
export function XafMapping({ xaf }: { xaf: Xaf }) {
    const t = useMessages();
    const x = t.beginbalans.xaf;
    const { money, date } = useFormat();
    const rows = xaf.rows ?? [];
    const codes = xaf.codes ?? [];
    const subkostenplaatsen = Object.values(xaf.subkostenplaatsen ?? {}).flat();
    const rubrieken: Numbered[] = RUBRIEKEN.map((rubriek) => ({
        value: rubriek,
        number: rubriek,
        name: t.rapporten.rubrieken[rubriek],
    }));
    const filed = xaf.filed ?? [];
    const form = useForm<{ rows: Choice[]; codes: CodeChoice[]; filed: FiledChoice[] }>({
        rows: rows.map((row) => ({
            id: row.id,
            account: row.account === null ? NEW : String(row.account),
            rgs_code: row.rgsCode ?? '',
            kostenplaats: '',
        })),
        codes: codes.map((code) => ({
            id: code.id,
            kostenplaats: code.kostenplaats === null ? '' : String(code.kostenplaats),
            subkostenplaats: '',
            btw_code: '',
        })),
        filed: filed.map((tijdvak) => ({ starts_on: tijdvak.startsOn, aangegeven_on: '' })),
    });
    const setCode = (index: number, change: Partial<CodeChoice>) =>
        form.setData(
            'codes',
            form.data.codes.map((choice, at) => (at === index ? { ...choice, ...change } : choice)),
        );
    const errors: Partial<Record<string, string>> = form.errors;
    const error = (field: string) => {
        const key = errors[field];
        return key === undefined ? undefined : validationMessage(t, key);
    };
    const set = (index: number, change: Partial<Choice>) =>
        form.setData(
            'rows',
            form.data.rows.map((choice, at) => (at === index ? { ...choice, ...change } : choice)),
        );

    return (
        <form
            className="flex max-w-5xl flex-col gap-4"
            onSubmit={(event) => {
                event.preventDefault();
                form.transform((data) => ({
                    rows: data.rows.map((choice) => ({
                        id: choice.id,
                        account: choice.account === NEW ? null : choice.account,
                        rgs_code: choice.account === NEW ? choice.rgs_code || null : null,
                        kostenplaats: choice.kostenplaats || null,
                    })),
                    codes: data.codes.map((choice) => ({
                        id: choice.id,
                        kostenplaats: choice.kostenplaats || null,
                        subkostenplaats: choice.subkostenplaats || null,
                        btw_code: choice.btw_code || null,
                    })),
                    filed: data.filed.map((choice) => ({
                        starts_on: choice.starts_on,
                        aangegeven_on: choice.aangegeven_on || null,
                    })),
                }));
                form.post(`${XAF}/bevestiging`, { preserveScroll: true });
            }}
        >
            <div>
                <h2 className="text-lg font-semibold">
                    {x.title(xaf.files.map((file) => file.fiscalYear).join(' + '))}
                </h2>
                <p className="text-sm text-muted-foreground">
                    {xaf.files.some((file) => file.kind === 'lopend')
                        ? x.switchLine(date(xaf.switchedOn))
                        : x.line(date(xaf.files[0]?.endsOn ?? xaf.switchedOn), money(xaf.result ?? 0))}
                </p>
            </div>
            {xaf.noVatCodes && (
                <Alert>
                    <TriangleAlertIcon />
                    <AlertDescription>{x.noVatCodes}</AlertDescription>
                </Alert>
            )}
            <ul className="divide-y rounded-lg border">
                {rows.map((row, index) => {
                    const choice = form.data.rows[index];
                    const side = row.balans ? 'B' : 'W';
                    const accounts: Numbered[] = [
                        { value: NEW, number: '', name: x.newAccount(row.number ?? '') },
                        ...(xaf.accounts ?? []).filter((account) => account.balans === row.balans),
                    ];
                    const id = `xaf-${row.id}`;
                    return (
                        <li
                            key={row.id}
                            className="grid gap-3 p-4 md:grid-cols-[minmax(0,1fr)_8rem_minmax(0,1.5fr)] md:items-start"
                        >
                            <div className="min-w-0">
                                <p className="font-medium break-words">
                                    <span className="tabular-nums">{row.accId}</span> {row.name}
                                </p>
                                {row.fileCode && (
                                    <p className="font-mono text-xs break-all text-muted-foreground">{row.fileCode}</p>
                                )}
                            </div>
                            <p className="tabular-nums md:text-right">
                                <span className="sr-only">{x.opening} </span>
                                {money(row.opening)}
                            </p>
                            <div className="flex min-w-0 flex-col gap-3">
                                <div className="flex flex-col gap-1">
                                    <NumberedSelect
                                        id={`${id}-account`}
                                        name={`rows[${index}][account]`}
                                        label={`${x.account} (${row.accId} ${row.name})`}
                                        labelClassName="sr-only"
                                        items={accounts}
                                        defaultValue={choice.account}
                                        onValue={(value) => set(index, { account: value })}
                                    />
                                    {error(`rows.${index}.account`) && (
                                        <FieldError>{error(`rows.${index}.account`)}</FieldError>
                                    )}
                                </div>
                                {choice.account === NEW && (
                                    <div className="flex flex-col gap-1">
                                        <NumberedSelect
                                            id={`${id}-rgs`}
                                            name={`rows[${index}][rgs_code]`}
                                            label={`${x.rgs} (${row.accId} ${row.name})`}
                                            labelClassName="sr-only"
                                            items={(xaf.rgsCodes ?? [])
                                                .filter((code) => code.startsWith(side))
                                                .map((code) => ({ value: code, number: '', name: code }))}
                                            defaultValue={choice.rgs_code || null}
                                            limit={50}
                                            placeholder={t.rekeningschema.searchCode}
                                            onValue={(value) => set(index, { rgs_code: value })}
                                        />
                                        {error(`rows.${index}.rgs_code`) && (
                                            <FieldError>{error(`rows.${index}.rgs_code`)}</FieldError>
                                        )}
                                    </div>
                                )}
                                {!row.balans && (
                                    <div className="flex flex-col gap-1">
                                        <NumberedSelect
                                            id={`${id}-kostenplaats`}
                                            name={`rows[${index}][kostenplaats]`}
                                            label={`${x.kostenplaats} (${row.accId} ${row.name})`}
                                            labelClassName="sr-only"
                                            items={xaf.kostenplaatsen ?? []}
                                            optional
                                            placeholder={x.kostenplaats}
                                            onValue={(value) => set(index, { kostenplaats: value })}
                                        />
                                        {error(`rows.${index}.kostenplaats`) && (
                                            <FieldError>{error(`rows.${index}.kostenplaats`)}</FieldError>
                                        )}
                                    </div>
                                )}
                            </div>
                        </li>
                    );
                })}
            </ul>
            {error('rows') && <p className="text-sm text-destructive">{error('rows')}</p>}
            {codes.length > 0 && (
                <>
                    <h3 className="font-semibold">{x.codes}</h3>
                    <ul className="divide-y rounded-lg border">
                        {codes.map((code, index) => {
                            const choice = form.data.codes[index];
                            const id = `xaf-code-${code.id}`;
                            const label = `${x.kinds[code.kind]} ${code.code}`;
                            const field = { cost: 'kostenplaats', project: 'subkostenplaats', vat: 'btw_code' }[
                                code.kind
                            ] as 'kostenplaats' | 'subkostenplaats' | 'btw_code';
                            const items = {
                                cost: xaf.kostenplaatsen ?? [],
                                project: subkostenplaatsen,
                                vat: rubrieken,
                            }[code.kind];
                            return (
                                <li
                                    key={code.id}
                                    className="grid gap-3 p-4 md:grid-cols-[minmax(0,1fr)_minmax(0,1.5fr)] md:items-start"
                                >
                                    <div className="min-w-0">
                                        <p className="font-medium break-words">{label}</p>
                                        {code.description && (
                                            <p className="text-sm break-words text-muted-foreground">
                                                {code.description}
                                            </p>
                                        )}
                                    </div>
                                    <div className="flex flex-col gap-1">
                                        <NumberedSelect
                                            id={`${id}-${field}`}
                                            name={`codes[${index}][${field}]`}
                                            label={x.mapFor(label)}
                                            labelClassName="sr-only"
                                            items={items}
                                            defaultValue={choice[field] || null}
                                            optional
                                            placeholder={x.targets[code.kind]}
                                            onValue={(value) => setCode(index, { [field]: value })}
                                        />
                                        {error(`codes.${index}.${field}`) && (
                                            <FieldError>{error(`codes.${index}.${field}`)}</FieldError>
                                        )}
                                    </div>
                                </li>
                            );
                        })}
                    </ul>
                    {error('codes') && <p className="text-sm text-destructive">{error('codes')}</p>}
                </>
            )}
            {filed.length > 0 && (
                <>
                    <h3 className="font-semibold">{x.filed}</h3>
                    <ul className="divide-y rounded-lg border">
                        {filed.map((tijdvak, index) => {
                            const id = `xaf-filed-${tijdvak.startsOn}`;
                            const period = `${date(tijdvak.startsOn)} – ${date(tijdvak.endsOn)}`;
                            const field = `filed.${index}.aangegeven_on`;
                            return (
                                <li
                                    key={tijdvak.startsOn}
                                    className="grid gap-3 p-4 md:grid-cols-[minmax(0,1fr)_minmax(0,1.5fr)] md:items-start"
                                >
                                    <p className="font-medium tabular-nums">{period}</p>
                                    <Field data-invalid={error(field) ? true : undefined}>
                                        <FieldLabel htmlFor={id} className="sr-only">
                                            {x.filedOn(period)}
                                        </FieldLabel>
                                        <Input
                                            id={id}
                                            type="date"
                                            aria-invalid={error(field) ? true : undefined}
                                            value={form.data.filed[index].aangegeven_on}
                                            onChange={(event) => {
                                                const on = event.currentTarget.value;
                                                form.setData(
                                                    'filed',
                                                    form.data.filed.map((choice, at) =>
                                                        at === index ? { ...choice, aangegeven_on: on } : choice,
                                                    ),
                                                );
                                            }}
                                        />
                                        <FieldError>{error(field)}</FieldError>
                                    </Field>
                                </li>
                            );
                        })}
                    </ul>
                </>
            )}
            <div className="flex flex-wrap gap-3">
                <Button type="submit" disabled={form.processing}>
                    {x.confirm}
                </Button>
                <Button
                    type="button"
                    variant="outline"
                    disabled={form.processing}
                    onClick={() => router.delete(XAF, { preserveScroll: true })}
                >
                    {x.discard}
                </Button>
            </div>
        </form>
    );
}
