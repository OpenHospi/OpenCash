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
                <Field data-invalid={errors.name ? true : undefined}>
                    <FieldLabel htmlFor="asset-name">{t.common.name}</FieldLabel>
                    <Input id="asset-name" name="name" maxLength={200} required />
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
                {opening && (
                    <>
                        <DatePicker name="purchased" label={v.purchased} error={error('purchased')} />
                        <AmountInput name="cost" label={v.cost} error={error('cost')} required />
                        <AmountInput
                            name="depreciated"
                            label={v.depreciatedSoFar}
                            defaultCents={0}
                            error={error('depreciated')}
                            required
                        />
                    </>
                )}
                <NumberedSelect
                    id="asset-kostenplaats"
                    name="kostenplaats"
                    label={t.common.kostenplaats}
                    items={kostenplaatsen}
                    defaultValue={line.kostenplaats ?? kostenplaatsen[0]?.value ?? null}
                />
                <Field data-invalid={errors.life ? true : undefined}>
                    <FieldLabel htmlFor="asset-life">{v.life}</FieldLabel>
                    <Input
                        id="asset-life"
                        name="life"
                        type="number"
                        min={1}
                        max={50}
                        inputMode="numeric"
                        className="max-w-24"
                        defaultValue={life ?? undefined}
                        required
                    />
                    <FieldDescription>
                        {v.method}: {v.linear}
                    </FieldDescription>
                    <FieldError>{error('life')}</FieldError>
                </Field>
                <AmountInput name="residual" label={v.residual} defaultCents={0} error={error('residual')} required />
                <AmountInput name="btw" label={v.btw} defaultCents={0} error={error('btw')} />
                <AmountInput name="btw_deducted" label={v.btwDeducted} defaultCents={0} error={error('btw_deducted')} />
            </div>
        </FormDialog>
    );
}
