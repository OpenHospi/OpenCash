// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { MailIcon } from 'lucide-react';
import { useState } from 'react';

import { FormDialog } from '@/components/form-dialog';
import { Button } from '@/components/ui/button';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Textarea } from '@/components/ui/textarea';
import { useMessages, validationMessage } from '@/lang';
import { useForm } from '@/lib/form';

/**
 * Lets the stichting's bestuur write a notice to one vereniging or, without `vereniging`, to every
 * vereniging; the app mails it to their bestuur and general e-mail address, which the admin never sees.
 */
export function AdminNotice({ base, vereniging }: { base: string; vereniging?: { id: number; name: string } }) {
    const t = useMessages();
    const a = t.admin;
    const [open, setOpen] = useState(false);
    const form = useForm({ vereniging: vereniging?.id ?? null, subject: '', body: '' });
    const error = (field: 'subject' | 'body') => form.errors[field] && validationMessage(t, form.errors[field]);
    const label = vereniging ? a.notice : a.noticeAll;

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
            trigger={
                <Button variant="outline">
                    <MailIcon data-icon="inline-start" />
                    {label}
                </Button>
            }
            title={vereniging ? a.noticeTitle(vereniging.name) : a.noticeAllTitle}
            line={a.noticeLine}
            submit={a.noticeSend}
            disabled={form.processing}
            onSubmit={() => form.post(`${base}/notices`, { onSuccess: () => setOpen(false) })}
        >
            <Field data-invalid={error('subject') ? true : undefined}>
                <FieldLabel htmlFor="notice-subject">{a.noticeSubject}</FieldLabel>
                <Input
                    id="notice-subject"
                    value={form.data.subject}
                    onChange={(event) => form.setData('subject', event.target.value)}
                    maxLength={150}
                    required
                    aria-invalid={error('subject') ? true : undefined}
                />
                <FieldError>{error('subject')}</FieldError>
            </Field>
            <Field data-invalid={error('body') ? true : undefined}>
                <FieldLabel htmlFor="notice-body">{a.noticeBody}</FieldLabel>
                <Textarea
                    id="notice-body"
                    value={form.data.body}
                    onChange={(event) => form.setData('body', event.target.value)}
                    maxLength={5000}
                    className="min-h-40"
                    required
                    aria-invalid={error('body') ? true : undefined}
                />
                <FieldError>{error('body')}</FieldError>
            </Field>
        </FormDialog>
    );
}
