// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { useForm } from '@inertiajs/react';
import { CheckIcon, MessageCircleQuestionIcon, XIcon } from 'lucide-react';
import { useState } from 'react';

import { FormDialog } from '@/components/form-dialog';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, FieldError, FieldLabel, FieldLegend, FieldSet } from '@/components/ui/field';
import { RadioGroup, RadioGroupItem } from '@/components/ui/radio-group';
import { Textarea } from '@/components/ui/textarea';
import { useFormat, useMessages, validationMessage } from '@/lang';
import type { Messages } from '@/lang/nl';

type Reason = keyof Messages['admin']['reasons'];

/** A question of the review with the penningmeester's answer. */
export interface AdminQuestion {
    record_id: number;
    vereniging_id: number;
    created_at: string;
    question: string;
    answer: string | null;
    answered_at: string | null;
}

/** Resets a form and its errors each time its dialog opens. */
function useDialog(reset: () => void) {
    const [open, setOpen] = useState(false);
    const onOpenChange = (opening: boolean) => {
        if (opening) {
            reset();
        }
        setOpen(opening);
    };
    return { open, onOpenChange, close: () => setOpen(false) };
}

/** The decisions on a pending vereniging: approve, ask a question, or reject with a fixed reason. */
export function ReviewDecisions({ name, href }: { name: string; href: string }) {
    return (
        <div className="flex flex-wrap gap-2">
            <Approve name={name} href={`${href}/approval`} />
            <Ask name={name} href={`${href}/questions`} />
            <Reject name={name} href={`${href}/rejection`} />
        </div>
    );
}

function Approve({ name, href }: { name: string; href: string }) {
    const a = useMessages().admin;
    const form = useForm({});
    const dialog = useDialog(() => form.clearErrors());

    return (
        <FormDialog
            open={dialog.open}
            onOpenChange={dialog.onOpenChange}
            trigger={
                <Button>
                    <CheckIcon data-icon="inline-start" />
                    {a.approve}
                </Button>
            }
            title={a.approveTitle(name)}
            line={a.approveLine}
            submit={a.approve}
            disabled={form.processing}
            onSubmit={() => form.post(href, { onSuccess: dialog.close })}
        />
    );
}

function Ask({ name, href }: { name: string; href: string }) {
    const t = useMessages();
    const a = t.admin;
    const form = useForm({ question: '' });
    const dialog = useDialog(() => {
        form.reset();
        form.clearErrors();
    });
    const error = form.errors.question && validationMessage(t, form.errors.question);

    return (
        <FormDialog
            open={dialog.open}
            onOpenChange={dialog.onOpenChange}
            trigger={
                <Button variant="outline">
                    <MessageCircleQuestionIcon data-icon="inline-start" />
                    {a.ask}
                </Button>
            }
            title={a.askTitle(name)}
            line={a.askLine}
            submit={t.admin.noticeSend}
            disabled={form.processing}
            onSubmit={() => form.post(href, { onSuccess: dialog.close })}
        >
            <Field data-invalid={error ? true : undefined}>
                <FieldLabel htmlFor="review-question">{a.question}</FieldLabel>
                <Textarea
                    id="review-question"
                    value={form.data.question}
                    onChange={(event) => form.setData('question', event.target.value)}
                    maxLength={500}
                    required
                    aria-invalid={error ? true : undefined}
                />
                <FieldError>{error}</FieldError>
            </Field>
        </FormDialog>
    );
}

function Reject({ name, href }: { name: string; href: string }) {
    const t = useMessages();
    const a = t.admin;
    const form = useForm<{ reason: Reason | ''; note: string }>({ reason: '', note: '' });
    const dialog = useDialog(() => {
        form.reset();
        form.clearErrors();
    });
    const reasonError = form.errors.reason && validationMessage(t, form.errors.reason);
    const noteError = form.errors.note && validationMessage(t, form.errors.note);

    return (
        <FormDialog
            open={dialog.open}
            onOpenChange={dialog.onOpenChange}
            trigger={
                <Button variant="destructive">
                    <XIcon data-icon="inline-start" />
                    {a.reject}
                </Button>
            }
            title={a.rejectTitle(name)}
            line={a.rejectLine}
            submit={a.reject}
            disabled={form.data.reason === '' || form.processing}
            onSubmit={() => form.post(href, { onSuccess: dialog.close })}
        >
            <FieldSet data-invalid={reasonError ? true : undefined}>
                <FieldLegend variant="label">{a.reason}</FieldLegend>
                <RadioGroup
                    value={form.data.reason}
                    onValueChange={(value) => form.setData('reason', value as Reason)}
                    aria-invalid={reasonError ? true : undefined}
                >
                    {(Object.keys(a.reasons) as Reason[]).map((key) => (
                        <Field key={key} orientation="horizontal">
                            <RadioGroupItem value={key} id={`rejection-${key}`} />
                            <FieldLabel htmlFor={`rejection-${key}`} className="font-normal">
                                {a.reasons[key]}
                            </FieldLabel>
                        </Field>
                    ))}
                </RadioGroup>
                <FieldError>{reasonError}</FieldError>
            </FieldSet>
            <Field data-invalid={noteError ? true : undefined}>
                <FieldLabel htmlFor="rejection-note">{a.note}</FieldLabel>
                <Textarea
                    id="rejection-note"
                    value={form.data.note}
                    onChange={(event) => form.setData('note', event.target.value)}
                    maxLength={2000}
                    aria-invalid={noteError ? true : undefined}
                />
                <FieldError>{noteError}</FieldError>
            </Field>
        </FormDialog>
    );
}

/** The team's questions to a vereniging, each with its answer once the penningmeester gave one. */
export function ReviewQuestions({ questions }: { questions: AdminQuestion[] }) {
    const a = useMessages().admin;
    const { dateTime } = useFormat();

    return (
        <Card>
            <CardHeader>
                <CardTitle>
                    <h2>{a.questions}</h2>
                </CardTitle>
            </CardHeader>
            <CardContent>
                <ol className="flex flex-col gap-4">
                    {questions.map((question) => (
                        <li key={question.record_id} className="flex flex-col gap-1">
                            <p className="text-muted-foreground">{a.asked(dateTime(question.created_at))}</p>
                            <p className="break-words whitespace-pre-line">
                                <span className="font-medium">{a.question}:</span> {question.question}
                            </p>
                            <p className="break-words whitespace-pre-line">
                                <span className="font-medium">{a.answer}:</span> {question.answer ?? a.noAnswer}
                            </p>
                        </li>
                    ))}
                </ol>
            </CardContent>
        </Card>
    );
}
