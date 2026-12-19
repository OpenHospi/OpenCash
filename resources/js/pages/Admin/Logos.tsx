// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, router } from '@inertiajs/react';
import { ImageIcon } from 'lucide-react';
import { useState } from 'react';

import type { AdminPerson } from '@/components/admin-sidebar';
import { FormDialog } from '@/components/form-dialog';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardFooter, CardHeader, CardTitle } from '@/components/ui/card';
import { Empty, EmptyHeader, EmptyMedia, EmptyTitle } from '@/components/ui/empty';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Textarea } from '@/components/ui/textarea';
import { AdminLayout } from '@/layouts/AdminLayout';
import { useFormat, useMessages, validationMessage } from '@/lang';
import { useForm } from '@/lib/form';

/** A logo that waits for the team's decision, with its vereniging's name. */
interface WaitingLogo {
    id: number;
    vereniging: number;
    name: string;
    uploadedAt: string;
}

interface Props {
    base: string;
    admin: AdminPerson;
    pendingCount: number;
    logoCount: number;
    logos: WaitingLogo[];
}

/** The logos the sign-in list shows only after the team approves them, the oldest first. */
export default function Logos({ base, admin, pendingCount, logoCount, logos }: Props) {
    const a = useMessages().admin;
    const { dateTime } = useFormat();

    return (
        <AdminLayout
            title={a.logos}
            base={base}
            admin={admin}
            pendingCount={pendingCount}
            logoCount={logoCount}
            section="logos"
        >
            {logos.length === 0 ? (
                <Empty className="border border-dashed">
                    <EmptyHeader>
                        <EmptyMedia variant="icon">
                            <ImageIcon />
                        </EmptyMedia>
                        <EmptyTitle>{a.logosEmpty}</EmptyTitle>
                    </EmptyHeader>
                </Empty>
            ) : (
                <ul className="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
                    {logos.map((logo) => (
                        <li key={logo.id}>
                            <Card>
                                <CardHeader>
                                    <CardTitle>
                                        <h2>
                                            <Link
                                                href={`${base}/verenigingen/${logo.vereniging}`}
                                                className="underline-offset-4 hover:underline"
                                            >
                                                {logo.name}
                                            </Link>
                                        </h2>
                                    </CardTitle>
                                </CardHeader>
                                <CardContent className="flex flex-col items-center gap-2">
                                    <img
                                        src={`${base}/logos/${logo.id}`}
                                        alt={a.logoOf(logo.name)}
                                        width={128}
                                        height={128}
                                        className="size-32 rounded-lg border bg-muted"
                                    />
                                    <p className="text-sm text-muted-foreground">
                                        {a.logoUploaded(dateTime(logo.uploadedAt))}
                                    </p>
                                </CardContent>
                                <CardFooter className="flex flex-wrap gap-2">
                                    <Button
                                        onClick={() =>
                                            router.post(
                                                `${base}/logos/${logo.id}/approval`,
                                                {},
                                                { preserveScroll: true },
                                            )
                                        }
                                    >
                                        {a.logoApprove}
                                    </Button>
                                    <Reject name={logo.name} href={`${base}/logos/${logo.id}/rejection`} />
                                </CardFooter>
                            </Card>
                        </li>
                    ))}
                </ul>
            )}
        </AdminLayout>
    );
}

/** Rejects a logo with the reason the bestuur reads in the app and in one mail. */
function Reject({ name, href }: { name: string; href: string }) {
    const t = useMessages();
    const a = t.admin;
    const [open, setOpen] = useState(false);
    const form = useForm({ reason: '' });
    const error = form.errors.reason && validationMessage(t, form.errors.reason);
    const id = `reject-${href}`;

    return (
        <FormDialog
            open={open}
            onOpenChange={(opening) => {
                if (opening) {
                    form.reset();
                    form.clearErrors();
                }
                setOpen(opening);
            }}
            trigger={<Button variant="outline">{a.logoReject}</Button>}
            title={a.logoRejectTitle(name)}
            line={a.reasonPrivacy}
            submit={a.logoReject}
            disabled={form.processing}
            onSubmit={() => form.post(href, { preserveScroll: true, onSuccess: () => setOpen(false) })}
        >
            <Field data-invalid={error ? true : undefined}>
                <FieldLabel htmlFor={id}>{a.reason}</FieldLabel>
                <Textarea
                    id={id}
                    value={form.data.reason}
                    onChange={(event) => form.setData('reason', event.target.value)}
                    maxLength={500}
                    required
                    aria-invalid={error ? true : undefined}
                />
                <FieldError>{error}</FieldError>
            </Field>
        </FormDialog>
    );
}
