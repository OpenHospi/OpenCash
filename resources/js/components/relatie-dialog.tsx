// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import type { ReactElement } from 'react';
import { useState } from 'react';

import { FormDialog } from '@/components/form-dialog';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { useMessages, validationMessage } from '@/lang';
import type { Messages } from '@/lang/nl';
import { useForm } from '@/lib/form';

/** What a relatie is to the vereniging. */
export type RelatieKind = keyof Messages['relaties']['kinds'];

/** A relatie as the form edits it. */
export interface RelatieFields {
    id: number;
    name: string;
    kind: RelatieKind;
    iban: string | null;
}

/** Adds a relatie, or edits `relatie` when it is given: its name, kind and IBAN. */
export function RelatieDialog({ relatie, trigger }: { relatie?: RelatieFields; trigger: ReactElement }) {
    const t = useMessages();
    const r = t.relaties;
    const [open, setOpen] = useState(false);
    const form = useForm({
        name: relatie?.name ?? '',
        kind: relatie?.kind ?? ('leverancier' as RelatieKind),
        iban: relatie?.iban ?? '',
    });
    const error = (field: keyof typeof form.data) => form.errors[field] && validationMessage(t, form.errors[field]);
    const kinds = (Object.keys(r.kinds) as RelatieKind[]).map((kind) => ({ value: kind, label: r.kinds[kind] }));
    const title = relatie ? r.edit : r.add;

    return (
        <FormDialog
            open={open}
            onOpenChange={(next) => {
                setOpen(next);
                if (!next) form.reset();
            }}
            trigger={trigger}
            title={title}
            submit={relatie ? t.common.save : r.add}
            disabled={form.processing}
            onSubmit={() => {
                const done = { preserveScroll: true, onSuccess: () => setOpen(false) };
                if (relatie) {
                    form.put(`/relaties/${relatie.id}`, done);
                } else {
                    form.post('/relaties', done);
                }
            }}
        >
            <Field data-invalid={error('name') ? true : undefined}>
                <FieldLabel htmlFor="relatie-name">{r.name}</FieldLabel>
                <Input
                    id="relatie-name"
                    value={form.data.name}
                    required
                    maxLength={200}
                    autoComplete="off"
                    aria-invalid={error('name') ? true : undefined}
                    onChange={(event) => form.setData('name', event.currentTarget.value)}
                />
                <FieldError>{error('name')}</FieldError>
            </Field>
            <Field>
                <FieldLabel htmlFor="relatie-kind">{r.kind}</FieldLabel>
                <Select
                    items={kinds}
                    value={form.data.kind}
                    onValueChange={(value: RelatieKind | null) => value && form.setData('kind', value)}
                >
                    <SelectTrigger id="relatie-kind" className="w-full">
                        <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                        {kinds.map((kind) => (
                            <SelectItem key={kind.value} value={kind.value}>
                                {kind.label}
                            </SelectItem>
                        ))}
                    </SelectContent>
                </Select>
            </Field>
            <Field data-invalid={error('iban') ? true : undefined}>
                <FieldLabel htmlFor="relatie-iban">{r.iban}</FieldLabel>
                <Input
                    id="relatie-iban"
                    value={form.data.iban}
                    autoComplete="off"
                    className="tabular-nums"
                    aria-invalid={error('iban') ? true : undefined}
                    onChange={(event) => form.setData('iban', event.currentTarget.value)}
                />
                <FieldError>{error('iban')}</FieldError>
            </Field>
        </FormDialog>
    );
}
