// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router, usePage } from '@inertiajs/react';
import { EraserIcon } from 'lucide-react';
import { useState } from 'react';

import { FormDialog } from '@/components/form-dialog';
import { Button } from '@/components/ui/button';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { useMessages, validationMessage } from '@/lang';

/** An item a redaction took out: the part, and the document and page it is on. */
export interface Redacted {
    part: 'description' | 'reason' | 'name' | 'counterparty' | 'page';
    document: number | null;
    page: number | null;
}

/** A document of the entry, with whether it holds a typed counterparty. */
export interface RedactableDocument {
    id: number;
    name: string;
    /** The pages of the file, past the previews too. */
    filePages: number;
    counterparty: boolean;
}

const GROUNDS = ['wet', 'rechter', 'autoriteit_persoonsgegevens', 'niet_nodig'] as const;

/**
 * Lets the penningmeester take one personal-data item out of a posted entry or its documents,
 * with the reason; the booking itself stays (verwerkersovereenkomst art. 7).
 */
export function RedactDialog({
    entry,
    hasReason,
    documents,
    redacted,
}: {
    entry: number;
    hasReason: boolean;
    documents: RedactableDocument[];
    redacted: Redacted[];
}) {
    const t = useMessages();
    const b = t.boeking;
    const errors = usePage<{ errors: Record<string, string> }>().props.errors ?? {};
    const [open, setOpen] = useState(false);
    const done = (item: Redacted) =>
        redacted.some(
            (other) => other.part === item.part && other.document === item.document && other.page === item.page,
        );
    const candidates: (Redacted & { label: string })[] = [
        { part: 'description', document: null, page: null, label: b.redactParts.description },
        ...(hasReason ? [{ part: 'reason' as const, document: null, page: null, label: b.redactParts.reason }] : []),
        ...documents.flatMap((document) => [
            { part: 'name' as const, document: document.id, page: null, label: b.redactParts.name(document.name) },
            ...(document.counterparty
                ? [
                      {
                          part: 'counterparty' as const,
                          document: document.id,
                          page: null,
                          label: b.redactParts.counterparty(document.name),
                      },
                  ]
                : []),
            ...Array.from({ length: document.filePages }, (_, index) => ({
                part: 'page' as const,
                document: document.id,
                page: index + 1,
                label: b.redactParts.page(document.name, index + 1),
            })),
        ]),
    ];
    const items = candidates
        .filter((item) => !done(item))
        .map((item) => ({ value: `${item.part}:${item.document ?? ''}:${item.page ?? ''}`, label: item.label }));
    const grounds = GROUNDS.map((ground) => ({ value: ground, label: b.redactGrounds[ground] }));
    const [what, setWhat] = useState<string | null>(null);
    const [ground, setGround] = useState<string | null>(null);

    if (items.length === 0) return null;

    return (
        <FormDialog
            trigger={
                <Button variant="ghost">
                    <EraserIcon data-icon="inline-start" />
                    {b.redact}
                </Button>
            }
            open={open}
            onOpenChange={setOpen}
            title={b.redact}
            line={b.redactLine}
            submit={b.redact}
            disabled={what === null || ground === null}
            onSubmit={() => {
                const [part, document, page] = (what ?? '').split(':');
                router.post(
                    `/boekingen/${entry}/verwijderingen`,
                    { part, document: document || null, page: page || null, ground },
                    {
                        preserveScroll: true,
                        onSuccess: () => {
                            setOpen(false);
                            setWhat(null);
                        },
                    },
                );
            }}
        >
            <Field data-invalid={errors.part ? true : undefined}>
                <FieldLabel htmlFor="redact-what">{b.redactWhat}</FieldLabel>
                <Select items={items} value={what} onValueChange={(value) => setWhat(value as string | null)}>
                    <SelectTrigger id="redact-what">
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
                <FieldError>{errors.part && validationMessage(t, errors.part)}</FieldError>
            </Field>
            <Field data-invalid={errors.ground ? true : undefined}>
                <FieldLabel htmlFor="redact-why">{b.redactWhy}</FieldLabel>
                <Select items={grounds} value={ground} onValueChange={(value) => setGround(value as string | null)}>
                    <SelectTrigger id="redact-why">
                        <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                        {grounds.map((item) => (
                            <SelectItem key={item.value} value={item.value}>
                                {item.label}
                            </SelectItem>
                        ))}
                    </SelectContent>
                </Select>
                <FieldError>{errors.ground && validationMessage(t, errors.ground)}</FieldError>
            </Field>
        </FormDialog>
    );
}
