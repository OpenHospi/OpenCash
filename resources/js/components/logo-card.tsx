// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { CircleCheckIcon, CircleXIcon, ClockIcon, ImageIcon, UploadIcon } from 'lucide-react';
import { type DragEvent, useId } from 'react';

import { Badge } from '@/components/ui/badge';
import { Card, CardContent } from '@/components/ui/card';
import { Field, FieldError } from '@/components/ui/field';
import { Spinner } from '@/components/ui/spinner';
import { useMessages, validationMessage } from '@/lang';
import { useForm } from '@/lib/form';

/** The newest logo with the team's decision on it; `decision` is null while it waits. */
export interface Logo {
    url: string;
    decision: 'approved' | 'rejected' | null;
    reason: string | null;
}

const UPLOAD = '/settings/logo';

const icons = { pending: ClockIcon, approved: CircleCheckIcon, rejected: CircleXIcon };

// The newest logo, where the team stands on it, and the upload for the bestuur. Members see a new
// logo at once; the sign-in page only once the team approves it.
export function LogoCard({ logo, canUpload }: { logo: Logo | null; canUpload: boolean }) {
    const t = useMessages();
    const l = t.logo;
    const id = useId();
    const form = useForm<{ file: File | null }>({ file: null });
    const error = form.errors.file;
    const state = logo?.decision ?? 'pending';
    const StateIcon = icons[state];

    // A chosen file uploads at once; the server checks and keeps it.
    const upload = (files: FileList | null) => {
        const file = files?.[0];
        if (!file) return;
        form.transform(() => ({ file }));
        form.post(UPLOAD, { preserveScroll: true });
    };
    const onDrop = (event: DragEvent<HTMLLabelElement>) => {
        event.preventDefault();
        upload(event.dataTransfer.files);
    };

    return (
        <Card>
            <CardContent className="grid items-start gap-6 sm:grid-cols-[auto_minmax(0,1fr)]">
                <div className="flex flex-col items-start gap-2">
                    {logo ? (
                        <img
                            src={logo.url}
                            alt={l.current}
                            width={96}
                            height={96}
                            className="size-24 rounded-lg border bg-muted object-contain"
                        />
                    ) : (
                        <div className="flex size-24 items-center justify-center rounded-lg border border-dashed bg-muted text-muted-foreground">
                            <ImageIcon aria-hidden className="size-6" />
                            <span className="sr-only">{l.none}</span>
                        </div>
                    )}
                    {logo && (
                        <div aria-live="polite" className="flex max-w-48 flex-col gap-1">
                            <Badge variant={state === 'rejected' ? 'destructive' : 'secondary'}>
                                <StateIcon />
                                {l.decisions[state]}
                            </Badge>
                            {logo.reason && (
                                <p className="text-sm wrap-anywhere">
                                    <span className="font-medium">{l.reason}: </span>
                                    {logo.reason}
                                </p>
                            )}
                        </div>
                    )}
                </div>
                {canUpload && (
                    <Field data-invalid={error ? true : undefined} className="min-w-0">
                        <label
                            onDragOver={(event) => event.preventDefault()}
                            onDrop={onDrop}
                            className="flex h-24 cursor-pointer flex-col items-center justify-center gap-1 rounded-lg border border-dashed border-input px-4 text-center transition-colors hover:bg-muted has-focus-visible:border-ring has-focus-visible:ring-[3px] has-focus-visible:ring-ring/50"
                        >
                            <input
                                id={id}
                                name="file"
                                type="file"
                                accept="image/png,image/jpeg,image/webp"
                                className="sr-only"
                                aria-invalid={error ? true : undefined}
                                aria-describedby={error ? `${id}-error` : undefined}
                                onChange={(event) => {
                                    upload(event.currentTarget.files);
                                    event.currentTarget.value = '';
                                }}
                            />
                            {form.processing ? (
                                <Spinner />
                            ) : (
                                <UploadIcon aria-hidden className="size-5 text-muted-foreground" />
                            )}
                            <span className="text-sm font-medium">{l.pick}</span>
                        </label>
                        <FieldError id={`${id}-error`}>{error && validationMessage(t, error)}</FieldError>
                    </Field>
                )}
            </CardContent>
        </Card>
    );
}
