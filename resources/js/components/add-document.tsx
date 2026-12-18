// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { useForm } from '@inertiajs/react';
import { PaperclipIcon } from 'lucide-react';
import { useState } from 'react';

import { FormDialog } from '@/components/form-dialog';
import { Button } from '@/components/ui/button';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { useMessages, validationMessage } from '@/lang';

/** Adds a new file, or a document still to link, to the posted entry; it then stays with it. */
export function AddDocument({
    entry,
    unlinked = [],
}: {
    entry: number;
    unlinked?: { value: string; label: string }[];
}) {
    const t = useMessages();
    const d = t.documenten;
    const [open, setOpen] = useState(false);
    const form = useForm<{ files: File | null; document: string | null }>({ files: null, document: null });
    const error = form.errors.files ?? form.errors.document;
    form.transform((data) => Object.fromEntries(Object.entries(data).filter(([, value]) => value !== null)));

    return (
        <FormDialog
            open={open}
            onOpenChange={(next) => {
                setOpen(next);
                if (!next) form.reset();
            }}
            trigger={
                <Button variant="outline" size="sm">
                    <PaperclipIcon data-icon="inline-start" />
                    {d.add}
                </Button>
            }
            title={d.add}
            submit={d.add}
            onSubmit={() => form.post(`/boekingen/${entry}/documenten`, { onSuccess: () => setOpen(false) })}
        >
            <Field data-invalid={error ? true : undefined}>
                <FieldLabel htmlFor="add-file">{d.newFile}</FieldLabel>
                <Input
                    id="add-file"
                    type="file"
                    accept="image/jpeg,image/png,image/webp,image/heic,image/heif,application/pdf"
                    disabled={form.data.document !== null}
                    aria-invalid={error ? true : undefined}
                    onChange={(event) => form.setData('files', event.currentTarget.files?.item(0) ?? null)}
                />
                <FieldError>{error && validationMessage(t, error)}</FieldError>
            </Field>
            {unlinked.length > 0 && (
                <Field>
                    <FieldLabel htmlFor="add-document">{d.choose}</FieldLabel>
                    <Select
                        items={unlinked}
                        value={form.data.document}
                        onValueChange={(value: string | null) => form.setData('document', value)}
                    >
                        <SelectTrigger id="add-document" disabled={form.data.files !== null}>
                            <SelectValue />
                        </SelectTrigger>
                        <SelectContent>
                            {unlinked.map((item) => (
                                <SelectItem key={item.value} value={item.value}>
                                    {item.label}
                                </SelectItem>
                            ))}
                        </SelectContent>
                    </Select>
                </Field>
            )}
        </FormDialog>
    );
}
