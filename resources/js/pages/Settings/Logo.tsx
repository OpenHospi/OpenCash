// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { CircleCheckIcon, CircleXIcon, ClockIcon, UploadIcon } from 'lucide-react';
import { type DragEvent, useId, useState } from 'react';

import { Hint } from '@/components/hint';
import { SettingsLayout } from '@/components/settings-layout';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardFooter, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, FieldError } from '@/components/ui/field';
import { Spinner } from '@/components/ui/spinner';
import { useMessages, validationMessage } from '@/lang';
import { useForm } from '@/lib/form';
import { useVerenigingSections } from '@/lib/settings-sections';

/** The newest logo with the team's decision on it; `decision` is null while it waits. */
interface Logo {
    url: string;
    decision: 'approved' | 'rejected' | null;
    reason: string | null;
}

interface Props {
    logo: Logo | null;
    canUpload: boolean;
}

const section = '/settings/logo';

const icons = { pending: ClockIcon, approved: CircleCheckIcon, rejected: CircleXIcon };

// The settings section Logo: the newest logo, where the team stands on it, and the upload for the
// bestuur. Members see a new logo at once; the sign-in page only once the team approves it.
export default function LogoSettings({ logo, canUpload }: Props) {
    const t = useMessages();
    const l = t.logo;
    const sections = useVerenigingSections();
    const id = useId();
    const [name, setName] = useState<string>();
    const form = useForm<{ file: File | null }>({ file: null });
    const error = form.errors.file;
    const state = logo?.decision ?? 'pending';
    const StateIcon = icons[state];

    const pick = (files: FileList | null) => {
        const file = files?.[0] ?? null;
        form.setData('file', file);
        setName(file?.name);
    };
    const onDrop = (event: DragEvent<HTMLLabelElement>) => {
        event.preventDefault();
        pick(event.dataTransfer.files);
    };

    return (
        <SettingsLayout title={t.settings.vereniging.title} sections={sections} current={section}>
            <Card>
                <CardHeader>
                    <CardTitle className="flex items-center gap-1">
                        <h2>{l.current}</h2>
                        <Hint text={l.public} />
                    </CardTitle>
                </CardHeader>
                <CardContent className="flex flex-col gap-4">
                    {logo ? (
                        <div className="flex flex-wrap items-center gap-4">
                            <img
                                src={logo.url}
                                alt={l.current}
                                width={96}
                                height={96}
                                className="size-24 rounded-lg border bg-muted"
                            />
                            <div aria-live="polite" className="flex min-w-0 flex-col gap-1">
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
                        </div>
                    ) : (
                        <p className="text-sm text-muted-foreground">{l.none}</p>
                    )}
                </CardContent>
                {canUpload && (
                    <form
                        onSubmit={(event) => {
                            event.preventDefault();
                            form.post(section, { preserveScroll: true, onSuccess: () => pick(null) });
                        }}
                    >
                        <CardContent>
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
                                        accept="image/png,image/jpeg,image/webp"
                                        className="sr-only"
                                        aria-invalid={error ? true : undefined}
                                        aria-describedby={error ? `${id}-error` : undefined}
                                        onChange={(event) => pick(event.currentTarget.files)}
                                    />
                                    <UploadIcon aria-hidden className="size-5 text-muted-foreground" />
                                    <span className="font-medium">{l.pick}</span>
                                    {name && <span className="text-sm break-all text-muted-foreground">{name}</span>}
                                </label>
                                <FieldError id={`${id}-error`}>{error && validationMessage(t, error)}</FieldError>
                            </Field>
                        </CardContent>
                        <CardFooter className="mt-4">
                            <Button type="submit" disabled={!form.data.file || form.processing}>
                                {form.processing && <Spinner data-icon="inline-start" />}
                                {l.upload}
                            </Button>
                        </CardFooter>
                    </form>
                )}
            </Card>
        </SettingsLayout>
    );
}
