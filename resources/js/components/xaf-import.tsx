// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router, useForm } from '@inertiajs/react';
import { UploadIcon } from 'lucide-react';
import { useState } from 'react';

import { FormDialog } from '@/components/form-dialog';
import { type Numbered, NumberedSelect } from '@/components/numbered-select';
import { Button } from '@/components/ui/button';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { useFormat, useMessages, validationMessage } from '@/lang';

const XAF = '/beginbalans/xaf';
/** The value of the choice for a new account in the account select. */
const NEW = 'new';

/** An account of the read-in file with what OpenCash proposes for it. */
interface Row {
    id: number;
    accId: string;
    name: string;
    balans: boolean;
    fileCode: string | null;
    /** The saldo at the end of the imported year, debit positive. */
    closing: number;
    account: number | null;
    rgsCode: string | null;
    /** The number a new account gets. */
    number: string | null;
}

/** The read-in XAF: the year it came from, and while it waits its mapping and what to map to. */
export interface Xaf {
    fiscalYear: string;
    endsOn?: string;
    /** The result of the imported year, credit positive. */
    result?: number;
    rows?: Row[];
    accounts?: (Numbered & { balans: boolean })[];
    rgsCodes?: string[];
    kostenplaatsen?: Numbered[];
}

interface Choice {
    id: number;
    account: string;
    rgs_code: string;
    kostenplaats: string;
}

/** Reads in the XAF of the last boekjaar the vereniging closed elsewhere. */
export function XafUpload() {
    const t = useMessages();
    const x = t.beginbalans.xaf;
    const [open, setOpen] = useState(false);
    const form = useForm<{ file: File | null }>({ file: null });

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
            <Field data-invalid={form.errors.file ? true : undefined}>
                <FieldLabel htmlFor="xaf-file">{x.file}</FieldLabel>
                <Input
                    id="xaf-file"
                    type="file"
                    accept=".xaf,.xml,application/xml,text/xml"
                    required
                    aria-invalid={form.errors.file ? true : undefined}
                    onChange={(event) => form.setData('file', event.currentTarget.files?.[0] ?? null)}
                />
                <FieldError>{form.errors.file && validationMessage(t, form.errors.file)}</FieldError>
            </Field>
        </FormDialog>
    );
}

/** Maps each account of the read-in file to an OpenCash account, then posts the beginbalans. */
export function XafMapping({ xaf }: { xaf: Xaf }) {
    const t = useMessages();
    const x = t.beginbalans.xaf;
    const { money, date } = useFormat();
    const rows = xaf.rows ?? [];
    const form = useForm<{ rows: Choice[] }>({
        rows: rows.map((row) => ({
            id: row.id,
            account: row.account === null ? NEW : String(row.account),
            rgs_code: row.rgsCode ?? '',
            kostenplaats: '',
        })),
    });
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
                }));
                form.post(`${XAF}/bevestiging`, { preserveScroll: true });
            }}
        >
            <div>
                <h2 className="text-lg font-semibold">{x.title(xaf.fiscalYear)}</h2>
                {xaf.endsOn && (
                    <p className="text-sm text-muted-foreground">{x.line(date(xaf.endsOn), money(xaf.result ?? 0))}</p>
                )}
            </div>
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
                                <span className="sr-only">{x.closing} </span>
                                {money(row.closing)}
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
