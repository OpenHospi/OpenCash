// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { usePage } from '@inertiajs/react';
import { CircleCheckIcon, ExternalLinkIcon, TriangleAlertIcon, UploadIcon } from 'lucide-react';
import { type DragEvent, useId, useState } from 'react';

import { Alert, AlertDescription } from '@/components/ui/alert';
import { Button, buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, FieldError } from '@/components/ui/field';
import { Spinner } from '@/components/ui/spinner';
import { useMessages, validationMessage } from '@/lang';
import type { Messages } from '@/lang/nl';
import { useForm } from '@/lib/form';

/** KVK's page where a vereniging orders its digitally certified extract. */
const ORDER = 'https://www.kvk.nl/producten-bestellen/uittreksel-handelsregister-kamer-van-koophandel/';

/** What the last check of the uploaded extract found; never a pass, which ends the ask. */
export interface KvkExtractAsk {
    outcome: keyof Messages['kvkUittreksel']['outcomes'] | null;
}

/**
 * Asks a bestuurslid of a pending vereniging for its signed KvK extract, which moves the
 * application up the review queue; shows why the last one did not pass, or that it did.
 */
export function KvkExtractCard({ ask }: { ask: KvkExtractAsk | null }) {
    const t = useMessages();
    const k = t.kvkUittreksel;
    const passed = usePage().flash.kvkExtract === 'passed';
    const id = useId();
    const [name, setName] = useState<string>();
    const form = useForm<{ file: File | null }>({ file: null });

    if (passed) {
        return (
            <Alert>
                <CircleCheckIcon />
                <AlertDescription>{k.passed}</AlertDescription>
            </Alert>
        );
    }
    if (!ask) return null;

    const pick = (files: FileList | null) => {
        const file = files?.[0] ?? null;
        form.setData('file', file);
        setName(file?.name);
    };
    const onDrop = (event: DragEvent<HTMLLabelElement>) => {
        event.preventDefault();
        pick(event.dataTransfer.files);
    };
    const error = form.errors.file;

    return (
        <Card id="kvk-uittreksel" className="scroll-mt-20">
            <CardHeader>
                <CardTitle>
                    <h2>{k.title}</h2>
                </CardTitle>
                <CardDescription>{k.description}</CardDescription>
            </CardHeader>
            <form
                onSubmit={(event) => {
                    event.preventDefault();
                    form.post('/kvk-uittreksel', { preserveScroll: true, onSuccess: () => setName(undefined) });
                }}
            >
                <CardContent className="flex flex-col gap-4">
                    {ask.outcome && (
                        <Alert variant="destructive">
                            <TriangleAlertIcon />
                            <AlertDescription>{k.outcomes[ask.outcome]}</AlertDescription>
                        </Alert>
                    )}
                    <Field data-invalid={error ? true : undefined}>
                        <label
                            onDragOver={(event) => event.preventDefault()}
                            onDrop={onDrop}
                            className="flex cursor-pointer flex-col items-center gap-1 rounded-lg border border-dashed border-input px-4 py-6 text-center transition-colors hover:bg-muted has-focus-visible:border-ring has-focus-visible:ring-[3px] has-focus-visible:ring-ring/50"
                        >
                            <input
                                id={id}
                                name="file"
                                type="file"
                                accept="application/pdf,.pdf"
                                className="sr-only"
                                aria-invalid={error ? true : undefined}
                                onChange={(event) => pick(event.currentTarget.files)}
                            />
                            <UploadIcon aria-hidden className="size-5 text-muted-foreground" />
                            <span className="font-medium">{k.pick}</span>
                            {name && <span className="text-sm break-all text-muted-foreground">{name}</span>}
                        </label>
                        <FieldError>{error && validationMessage(t, error)}</FieldError>
                    </Field>
                </CardContent>
                <CardFooter className="mt-4 flex flex-wrap gap-2">
                    <Button type="submit" disabled={!form.data.file || form.processing}>
                        {form.processing && <Spinner data-icon="inline-start" />}
                        {k.upload}
                    </Button>
                    <a href={ORDER} target="_blank" rel="noreferrer" className={buttonVariants({ variant: 'ghost' })}>
                        {k.order}
                        <ExternalLinkIcon data-icon="inline-end" />
                    </a>
                </CardFooter>
            </form>
        </Card>
    );
}
