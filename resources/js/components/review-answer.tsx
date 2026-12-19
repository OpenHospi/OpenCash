// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { useForm } from '@inertiajs/react';
import { useState } from 'react';

import { FormDialog } from '@/components/form-dialog';
import { Button } from '@/components/ui/button';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Textarea } from '@/components/ui/textarea';
import { useMessages, validationMessage } from '@/lang';

/** Lets the penningmeester answer the OpenCash team's question on the signup; the team reads it in the admin. */
export function ReviewAnswer({ question }: { question: { id: number; text: string } }) {
    const t = useMessages();
    const b = t.banner;
    const [open, setOpen] = useState(false);
    const form = useForm({ answer: '' });
    const error = form.errors.answer && validationMessage(t, form.errors.answer);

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
            trigger={<Button size="sm">{b.answer}</Button>}
            title={b.answerTitle}
            line={question.text}
            submit={b.answerSend}
            disabled={form.processing}
            onSubmit={() =>
                form.post(`/aanmelding/vragen/${question.id}/antwoord`, {
                    preserveScroll: true,
                    onSuccess: () => setOpen(false),
                })
            }
        >
            <Field data-invalid={error ? true : undefined}>
                <FieldLabel htmlFor="review-answer">{b.answerLabel}</FieldLabel>
                <Textarea
                    id="review-answer"
                    value={form.data.answer}
                    onChange={(event) => form.setData('answer', event.target.value)}
                    maxLength={2000}
                    className="min-h-32"
                    required
                    aria-invalid={error ? true : undefined}
                />
                <FieldError>{error}</FieldError>
            </Field>
        </FormDialog>
    );
}
