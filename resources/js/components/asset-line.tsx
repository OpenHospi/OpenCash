// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { InfoIcon, PackagePlusIcon } from 'lucide-react';

import type { Account } from '@/components/AccountSearch';
import { Button } from '@/components/ui/button';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { useFormat, useMessages } from '@/lang';
import { cn } from 'cn';

/** The vereniging's activeringsgrens in cents and afschrijvingstermijn in years; either may be unset. */
export interface AssetSettings {
    activeringsgrens: number | null;
    afschrijvingstermijn: number | null;
}

/** The asset a booking line makes, as the form holds it. */
export interface AssetDraft {
    name: string;
    life: string;
}

/** What a line on `account` of `cents` shows: the asset to make, a hint at the grens, or nothing. */
export function assetState(account: Account | undefined, cents: number | null, grens: number | null) {
    if (!account) return 'none';
    if (account.small) return grens !== null && cents !== null && cents >= grens ? 'over' : 'none';
    if (!account.asset) return 'none';
    return grens !== null && cents !== null && cents < grens ? 'under' : 'make';
}

/**
 * Under a booking line: on an asset account the name and life of the asset the booking makes, a
 * hint when the amount stays under the activeringsgrens, and on the small-purchases account a
 * hint when it reaches it. A hint only offers the other account; the booking stays as it is.
 */
export function AssetLine({
    id,
    field,
    account,
    cents,
    settings,
    accounts,
    asset,
    onAsset,
    onSwitch,
    errors,
    className,
}: {
    id: string;
    /** The form name the fields submit under, such as `lines[0][asset]`; none for a form that posts its state. */
    field?: string;
    account: Account | undefined;
    /** The amount excluding btw, which the grens applies to. */
    cents: number | null;
    settings: AssetSettings;
    /** The accounts the line may move to. */
    accounts: Account[];
    asset: AssetDraft;
    onAsset: (asset: AssetDraft) => void;
    onSwitch: (account: Account) => void;
    errors?: { name?: string; life?: string };
    className?: string;
}) {
    const t = useMessages();
    const v = t.vasteActiva;
    const { money } = useFormat();
    const grens = settings.activeringsgrens;
    const state = assetState(account, cents, grens);
    if (state === 'none') return null;
    if (state === 'over' || state === 'under') {
        const other = accounts.find((item) => (state === 'over' ? item.asset : item.small));
        return (
            <p className={cn('flex flex-wrap items-center gap-x-2 gap-y-1 text-sm text-muted-foreground', className)}>
                <InfoIcon className="size-4 shrink-0" aria-hidden />
                {(state === 'over' ? v.overThreshold : v.underThreshold)(money(grens ?? 0))}
                {other && (
                    <Button
                        type="button"
                        variant="link"
                        size="sm"
                        className="h-auto px-0"
                        onClick={() => onSwitch(other)}
                    >
                        {v.bookOn(`${other.number} ${other.name}`)}
                    </Button>
                )}
            </p>
        );
    }
    return (
        <fieldset
            className={cn(
                'grid gap-3 rounded-md border bg-muted/40 p-3 sm:grid-cols-[minmax(0,1fr)_7rem] sm:items-start',
                className,
            )}
        >
            <legend className="float-left col-span-full flex items-center gap-1.5 text-sm font-medium">
                <PackagePlusIcon className="size-4" aria-hidden />
                {v.make}
            </legend>
            <Field data-invalid={errors?.name ? true : undefined} className="col-start-1">
                <FieldLabel htmlFor={`${id}-asset-name`}>{v.assetName}</FieldLabel>
                <Input
                    id={`${id}-asset-name`}
                    name={field && `${field}[name]`}
                    value={asset.name}
                    maxLength={200}
                    required
                    aria-invalid={errors?.name ? true : undefined}
                    onChange={(event) => onAsset({ ...asset, name: event.currentTarget.value })}
                />
                <FieldError>{errors?.name}</FieldError>
            </Field>
            <Field data-invalid={errors?.life ? true : undefined}>
                <FieldLabel htmlFor={`${id}-asset-life`}>{v.lifeShort}</FieldLabel>
                <Input
                    id={`${id}-asset-life`}
                    name={field && `${field}[life]`}
                    type="number"
                    inputMode="numeric"
                    min={1}
                    max={50}
                    value={asset.life}
                    required
                    aria-invalid={errors?.life ? true : undefined}
                    onChange={(event) => onAsset({ ...asset, life: event.currentTarget.value })}
                />
                <FieldError>{errors?.life}</FieldError>
            </Field>
        </fieldset>
    );
}
