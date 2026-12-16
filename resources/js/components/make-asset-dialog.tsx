// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import type { ReactElement } from 'react';

import { AmountInput } from '@/components/AmountInput';
import { FormDialog } from '@/components/form-dialog';
import { type Numbered, NumberedSelect } from '@/components/numbered-select';
import { Field, FieldDescription, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { useFormat, useMessages } from '@/lang';

/** The booking line an asset is made from; the server fills the cost and the date. */
export interface AssetLine {
    date: string;
    cost: number;
    kostenplaats?: string | null;
}

/** Makes a fixed asset of a booking line on an asset account: name, kostenplaats, life and residual value. */
export function MakeAssetDialog({
    trigger,
    line,
    kostenplaatsen,
}: {
    trigger: ReactElement;
    line: AssetLine;
    kostenplaatsen: Numbered[];
}) {
    const t = useMessages();
    const v = t.vasteActiva;
    const { date, money } = useFormat();

    return (
        <FormDialog
            trigger={trigger}
            title={v.make}
            line={v.makeLine(money(line.cost), date(line.date))}
            submit={v.make}
        >
            <Field>
                <FieldLabel htmlFor="asset-name">{t.common.name}</FieldLabel>
                <Input id="asset-name" name="name" required />
            </Field>
            <NumberedSelect
                id="asset-kostenplaats"
                name="kostenplaats"
                label={t.common.kostenplaats}
                items={kostenplaatsen}
                defaultValue={line.kostenplaats ?? null}
            />
            <Field>
                <FieldLabel htmlFor="asset-life">{v.life}</FieldLabel>
                <Input
                    id="asset-life"
                    name="life"
                    type="number"
                    min={1}
                    max={50}
                    inputMode="numeric"
                    className="max-w-24"
                    required
                />
                <FieldDescription>
                    {v.method}: {v.linear}
                </FieldDescription>
            </Field>
            <AmountInput name="residual" label={v.residual} defaultCents={0} required />
        </FormDialog>
    );
}
