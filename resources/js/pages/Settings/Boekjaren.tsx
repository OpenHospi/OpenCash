// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, router } from '@inertiajs/react';
import { CheckIcon, LockIcon, PlusIcon } from 'lucide-react';
import { useRef, useState } from 'react';

import { DatePicker } from '@/components/DatePicker';
import { FormDialog } from '@/components/form-dialog';
import { SettingsLayout } from '@/components/settings-layout';
import {
    AlertDialog,
    AlertDialogAction,
    AlertDialogCancel,
    AlertDialogContent,
    AlertDialogDescription,
    AlertDialogFooter,
    AlertDialogHeader,
    AlertDialogTitle,
} from '@/components/ui/alert-dialog';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { Textarea } from '@/components/ui/textarea';
import { useVerenigingSections } from '@/lib/settings-sections';
import { useFormat, useMessages, validationMessage } from '@/lang';
import type { Messages } from '@/lang/nl';

type State = keyof Messages['boekjaren']['status'];

interface Boekjaar {
    id: number;
    label: string;
    from: string;
    to: string;
    state: State;
    alv: string | null;
    first: boolean;
}

type Errors = Partial<Record<'ends_on' | 'statuten_on' | 'boekjaar' | 'reason' | 'alv_on', string>>;

interface Props {
    boekjaren: Boekjaar[];
    /** The twelve months the next boekjaar spans. */
    next: { from: string; to: string } | null;
    /** The RGS release the next boekjaar opens on, when the penningmeester confirmed a move. */
    rgs: string | null;
    canEdit: boolean;
    errors: Errors;
}

const SETTINGS = '/settings/boekjaren';

type Dialog = { kind: 'close' | 'reopen' | 'adopt'; boekjaar: Boekjaar } | null;

// The settings section Boekjaren: each boekjaar open, afgesloten or vastgesteld (docs/ARCHITECTURE.md
// 4.12). Only the penningmeester opens, closes, reopens and records the vaststelling.
export default function Boekjaren({ boekjaren, next, rgs, canEdit, errors }: Props) {
    const t = useMessages();
    const b = t.boekjaren;
    const format = useFormat();
    const sections = useVerenigingSections();
    const [dialog, setDialog] = useState<Dialog>(null);
    const fields = useRef<HTMLDivElement>(null);
    const close = (open: boolean) => !open && setDialog(null);
    const error = (field: keyof Errors) => errors[field] && validationMessage(t, errors[field]);
    const post = (action: string, data: Record<string, string> = {}) =>
        dialog &&
        router.post(`${SETTINGS}/${dialog.boekjaar.id}/${action}`, data, {
            preserveScroll: true,
            preserveState: true,
            onSuccess: () => setDialog(null),
        });
    const year = dialog?.boekjaar.label ?? '';
    // A Mollie-saldo that differs from Mollie, or a Mollie out of reach, asks why the boekjaar closes anyway.
    const mollieWarning = dialog?.kind === 'close' && errors.reason?.startsWith('mollie') === true;

    return (
        <SettingsLayout title={t.settings.vereniging.title} sections={sections} current={SETTINGS}>
            {errors.boekjaar && (
                <p role="alert" className="text-sm text-destructive">
                    {error('boekjaar')}
                </p>
            )}
            <div className="overflow-x-auto rounded-lg border">
                <Table>
                    <TableCaption className="sr-only">{b.caption}</TableCaption>
                    <TableHeader className="bg-muted">
                        <TableRow>
                            <TableHead scope="col">{t.common.boekjaar}</TableHead>
                            <TableHead scope="col" className="hidden sm:table-cell">
                                {b.period}
                            </TableHead>
                            <TableHead scope="col">{t.common.status}</TableHead>
                            {canEdit && (
                                <TableHead scope="col">
                                    <span className="sr-only">{t.common.actions}</span>
                                </TableHead>
                            )}
                        </TableRow>
                    </TableHeader>
                    <TableBody>
                        {boekjaren.map((boekjaar) => (
                            <TableRow key={boekjaar.id}>
                                <TableHead scope="row" className="font-medium tabular-nums">
                                    {boekjaar.label}
                                </TableHead>
                                <TableCell className="hidden tabular-nums sm:table-cell">
                                    {format.date(boekjaar.from)} – {format.date(boekjaar.to)}
                                </TableCell>
                                <TableCell>
                                    <Badge
                                        variant={
                                            boekjaar.state === 'open'
                                                ? 'default'
                                                : boekjaar.state === 'afgesloten'
                                                  ? 'secondary'
                                                  : 'outline'
                                        }
                                    >
                                        {boekjaar.state === 'afgesloten' ? (
                                            <LockIcon />
                                        ) : boekjaar.state === 'vastgesteld' ? (
                                            <CheckIcon />
                                        ) : null}
                                        {b.status[boekjaar.state]}
                                    </Badge>
                                    {boekjaar.alv && (
                                        <div className="mt-1 text-muted-foreground">
                                            {b.adoptedOn(format.date(boekjaar.alv))}
                                        </div>
                                    )}
                                </TableCell>
                                {canEdit && (
                                    <TableCell className="text-right">
                                        <div className="flex flex-wrap justify-end gap-2">
                                            {boekjaar.state === 'open' && boekjaar.first && (
                                                <Button
                                                    variant="ghost"
                                                    size="sm"
                                                    nativeButton={false}
                                                    render={<Link href="/beginbalans" />}
                                                >
                                                    {t.navigation.beginbalans}
                                                </Button>
                                            )}
                                            {boekjaar.state === 'open' && (
                                                <Button
                                                    variant="outline"
                                                    size="sm"
                                                    aria-label={b.closeTitle(boekjaar.label)}
                                                    onClick={() => setDialog({ kind: 'close', boekjaar })}
                                                >
                                                    {b.close}
                                                </Button>
                                            )}
                                            {boekjaar.state === 'afgesloten' && (
                                                <>
                                                    <Button
                                                        variant="outline"
                                                        size="sm"
                                                        aria-label={b.reopenTitle(boekjaar.label)}
                                                        onClick={() => setDialog({ kind: 'reopen', boekjaar })}
                                                    >
                                                        {b.reopen}
                                                    </Button>
                                                    <Button
                                                        size="sm"
                                                        aria-label={b.adoptTitle(boekjaar.label)}
                                                        onClick={() => setDialog({ kind: 'adopt', boekjaar })}
                                                    >
                                                        {b.adopt}
                                                    </Button>
                                                </>
                                            )}
                                        </div>
                                    </TableCell>
                                )}
                            </TableRow>
                        ))}
                    </TableBody>
                </Table>
            </div>
            {canEdit && next && <OpenNext next={next} rgs={rgs} errors={errors} />}
            <AlertDialog open={dialog?.kind === 'close'} onOpenChange={close}>
                <AlertDialogContent>
                    <AlertDialogHeader>
                        <AlertDialogTitle>{b.closeTitle(year)}</AlertDialogTitle>
                        <AlertDialogDescription>{b.closeLine}</AlertDialogDescription>
                    </AlertDialogHeader>
                    {mollieWarning && (
                        <div ref={dialog?.kind === 'close' ? fields : undefined}>
                            <Field data-invalid>
                                <FieldLabel htmlFor="close-reason">{b.reason}</FieldLabel>
                                <Textarea id="close-reason" name="reason" required maxLength={500} aria-invalid />
                                <FieldError>{error('reason')}</FieldError>
                            </Field>
                        </div>
                    )}
                    <AlertDialogFooter>
                        <AlertDialogCancel>{t.common.cancel}</AlertDialogCancel>
                        <AlertDialogAction
                            onClick={() => {
                                const reason = fields.current?.querySelector<HTMLTextAreaElement>('textarea')?.value;
                                post('afsluiting', mollieWarning && reason !== undefined ? { reason } : {});
                            }}
                        >
                            {b.close}
                        </AlertDialogAction>
                    </AlertDialogFooter>
                </AlertDialogContent>
            </AlertDialog>
            <FormDialog
                open={dialog?.kind === 'reopen'}
                onOpenChange={close}
                title={b.reopenTitle(year)}
                submit={b.reopen}
                onSubmit={() => {
                    const reason = fields.current?.querySelector<HTMLTextAreaElement>('textarea')?.value ?? '';
                    post('heropening', { reason });
                }}
            >
                <div ref={dialog?.kind === 'reopen' ? fields : undefined}>
                    <Field data-invalid={errors.reason ? true : undefined}>
                        <FieldLabel htmlFor="reopen-reason">{b.reason}</FieldLabel>
                        <Textarea
                            id="reopen-reason"
                            name="reason"
                            required
                            maxLength={500}
                            aria-invalid={errors.reason ? true : undefined}
                        />
                        <FieldError>{error('reason')}</FieldError>
                    </Field>
                </div>
            </FormDialog>
            <FormDialog
                open={dialog?.kind === 'adopt'}
                onOpenChange={close}
                title={b.adoptTitle(year)}
                submit={b.adopt}
                onSubmit={() => {
                    const on = fields.current?.querySelector<HTMLInputElement>('input[name="alv_on"]')?.value ?? '';
                    post('vaststelling', { alv_on: on });
                }}
            >
                <div ref={dialog?.kind === 'adopt' ? fields : undefined}>
                    <DatePicker name="alv_on" label={b.alvDate} error={error('alv_on')} />
                </div>
            </FormDialog>
        </SettingsLayout>
    );
}

/** Opens the boekjaar after the last one: twelve months, or a transition year after a statuten change. */
function OpenNext({ next, rgs, errors }: { next: NonNullable<Props['next']>; rgs: string | null; errors: Errors }) {
    const t = useMessages();
    const b = t.boekjaren;
    const format = useFormat();
    const fields = useRef<HTMLDivElement>(null);
    const [open, setOpen] = useState(false);
    const [transition, setTransition] = useState(false);
    const error = (field: keyof Errors) => errors[field] && validationMessage(t, errors[field]);
    const line = b.openNextLine(format.date(next.from), format.date(next.to));

    return (
        <FormDialog
            open={open}
            onOpenChange={(value) => {
                setOpen(value);
                if (!value) setTransition(false);
            }}
            trigger={
                <Button variant="outline" className="self-start">
                    <PlusIcon data-icon="inline-start" />
                    {b.openNext}
                </Button>
            }
            title={b.openNext}
            line={rgs ? `${line} · ${b.rgs(rgs)}` : line}
            submit={b.openNext}
            onSubmit={() => {
                const value = (name: string) =>
                    fields.current?.querySelector<HTMLInputElement>(`input[name="${name}"]`)?.value ?? '';
                router.post(
                    SETTINGS,
                    transition ? { ends_on: value('ends_on'), statuten_on: value('statuten_on') } : {},
                    { preserveScroll: true, preserveState: true, onSuccess: () => setOpen(false) },
                );
            }}
        >
            <div ref={fields} className="flex flex-col gap-4">
                <Field orientation="horizontal">
                    <Checkbox
                        id="boekjaar-transition"
                        checked={transition}
                        onCheckedChange={(checked) => setTransition(checked === true)}
                    />
                    <FieldLabel htmlFor="boekjaar-transition">{b.transition}</FieldLabel>
                </Field>
                {transition && (
                    <>
                        <DatePicker name="ends_on" label={b.endsOn} error={error('ends_on')} />
                        <DatePicker name="statuten_on" label={b.statutenOn} error={error('statuten_on')} />
                    </>
                )}
            </div>
        </FormDialog>
    );
}
