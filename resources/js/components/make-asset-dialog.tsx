// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router, usePage } from '@inertiajs/react';
import { type ReactElement, type RefObject, useRef, useState } from 'react';

import { AmountInput } from '@/components/AmountInput';
import { DatePicker } from '@/components/DatePicker';
import { FormDialog } from '@/components/form-dialog';
import { type Numbered, NumberedSelect } from '@/components/numbered-select';
import { Field, FieldDescription, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { useFormat, useMessages, validationMessage } from '@/lang';

/** The booking line an asset is made from; the server fills the cost and the date. */
export interface AssetLine {
    line: number;
    date: string;
    cost: number;
    kostenplaats?: string | null;
    /** The name the dialog proposes: the description of the line's entry. */
    name?: string;
    /** Whether the vereniging was btw-plichtig on the line's date, which asks the btw for the herziening. */
    plichtig?: boolean;
    /** The voorbelasting the entry booked when the line is its only purchase; otherwise none, to type. */
    btw?: number | null;
}

/** Reads the fields of the form around `ref` as the strings a post sends, leaving out empty ones. */
export function fieldsOf(ref: RefObject<HTMLElement | null>): Record<string, string> {
    const form = ref.current?.closest('form');
    const data: Record<string, string> = {};
    if (form) {
        new FormData(form).forEach((value, key) => {
            if (typeof value === 'string' && value !== '') data[key] = value;
        });
    }
    return data;
}

const KINDS = ['roerende_zaak', 'onroerende_zaak', 'investeringsdienst'] as const;

/**
 * Makes a fixed asset of a booking line on an asset account: name, kind, kostenplaats, life,
 * residual value and the btw for the herziening. From the beginbalans (`opening`) the line holds
 * the book value, so the dialog also asks the original cost, the date of ingebruikname and the
 * depreciation so far; the server checks they fit in the line.
 */
export function MakeAssetDialog({
    trigger,
    line,
    kostenplaatsen,
    life = null,
    opening = false,
}: {
    trigger: ReactElement;
    line: AssetLine;
    kostenplaatsen: Numbered[];
    /** The vereniging's default useful life, if it set one. */
    life?: number | null;
    opening?: boolean;
}) {
    const t = useMessages();
    const v = t.vasteActiva;
    const { date, money } = useFormat();
    const errors = usePage<{ errors: Record<string, string> }>().props.errors ?? {};
    const error = (field: string) => errors[field] && validationMessage(t, errors[field]);
    const [open, setOpen] = useState(false);
    const fields = useRef<HTMLDivElement>(null);
    const items = KINDS.map((kind) => ({ value: kind, label: v.kinds[kind] }));

    return (
        <FormDialog
            trigger={trigger}
            open={open}
            onOpenChange={setOpen}
            title={v.make}
            line={(opening ? v.openingLine : v.makeLine)(money(line.cost), date(line.date))}
            submit={v.make}
            onSubmit={() =>
                router.post(
                    '/vaste-activa',
                    { ...fieldsOf(fields), line: String(line.line) },
                    { preserveScroll: true, preserveState: true, onSuccess: () => setOpen(false) },
                )
            }
        >
            <div ref={fields} className="contents">
                {error('line') && (
                    <p role="alert" className="text-sm text-destructive">
                        {error('line')}
                    </p>
                )}
                <div className="grid gap-4 sm:grid-cols-[minmax(0,3fr)_minmax(0,2fr)] sm:items-start">
                    <Field data-invalid={errors.name ? true : undefined}>
                        <FieldLabel htmlFor="asset-name">{t.common.name}</FieldLabel>
                        <Input id="asset-name" name="name" maxLength={200} defaultValue={line.name} required />
                        <FieldError>{error('name')}</FieldError>
                    </Field>
                    <Field>
                        <FieldLabel htmlFor="asset-kind">{v.kind}</FieldLabel>
                        <Select name="kind" items={items} defaultValue="roerende_zaak">
                            <SelectTrigger id="asset-kind">
                                <SelectValue />
                            </SelectTrigger>
                            <SelectContent>
                                {items.map((item) => (
                                    <SelectItem key={item.value} value={item.value}>
                                        {item.label}
                                    </SelectItem>
                                ))}
                            </SelectContent>
                        </Select>
                    </Field>
                </div>
                {opening && (
                    <>
                        <DatePicker name="purchased" label={v.purchased} error={error('purchased')} />
                        <div className="grid gap-4 sm:grid-cols-2 sm:items-start">
                            <AmountInput name="cost" label={v.cost} error={error('cost')} required />
                            <AmountInput
                                name="depreciated"
                                label={v.depreciatedSoFar}
                                defaultCents={0}
                                error={error('depreciated')}
                                required
                            />
                        </div>
                    </>
                )}
                <div>
                    <NumberedSelect
                        id="asset-kostenplaats"
                        name="kostenplaats"
                        label={t.common.kostenplaats}
                        items={kostenplaatsen}
                        defaultValue={line.kostenplaats ?? null}
                    />
                    <FieldError>{error('kostenplaats')}</FieldError>
                </div>
                <div className="grid gap-4 sm:grid-cols-2 sm:items-start">
                    <Field data-invalid={errors.life ? true : undefined}>
                        <FieldLabel htmlFor="asset-life">{v.life}</FieldLabel>
                        <Input
                            id="asset-life"
                            name="life"
                            type="number"
                            min={1}
                            max={50}
                            inputMode="numeric"
                            defaultValue={life ?? undefined}
                            required
                        />
                        <FieldDescription>
                            {v.method}: {v.linear}
                        </FieldDescription>
                        <FieldError>{error('life')}</FieldError>
                    </Field>
                    <AmountInput
                        name="residual"
                        label={v.residual}
                        defaultCents={0}
                        error={error('residual')}
                        required
                    />
                </div>
                {line.plichtig && (
                    <div className="grid gap-4 sm:grid-cols-2 sm:items-start">
                        <AmountInput
                            name="btw"
                            label={v.btw}
                            defaultCents={line.btw ?? undefined}
                            error={error('btw')}
                            required
                        />
                        <AmountInput
                            name="btw_deducted"
                            label={v.btwDeducted}
                            defaultCents={line.btw ?? undefined}
                            error={error('btw_deducted')}
                            required
                        />
                    </div>
                )}
            </div>
        </FormDialog>
    );
}
