// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, router } from '@inertiajs/react';
import { CalendarClockIcon, ChevronRightIcon, PencilIcon } from 'lucide-react';
import { useRef, useState } from 'react';

import { AmountInput } from '@/components/AmountInput';
import { DatePicker } from '@/components/DatePicker';
import { FormDialog } from '@/components/form-dialog';
import { fieldsOf } from '@/components/make-asset-dialog';
import { ExportMenu } from '@/components/export-menu';
import { Page } from '@/components/page';
import { Alert, AlertAction, AlertDescription, AlertTitle } from '@/components/ui/alert';
import {
    AlertDialog,
    AlertDialogCancel,
    AlertDialogContent,
    AlertDialogDescription,
    AlertDialogFooter,
    AlertDialogHeader,
    AlertDialogTitle,
    AlertDialogTrigger,
} from '@/components/ui/alert-dialog';
import { Badge } from '@/components/ui/badge';
import { Button, buttonVariants } from '@/components/ui/button';
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox } from '@/components/ui/checkbox';
import { Field, FieldDescription, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Textarea } from '@/components/ui/textarea';
import { useFormat, useMessages, validationMessage } from '@/lang';
import type { Messages } from '@/lang/nl';
import { useForm } from '@/lib/form';

type Item =
    | 'kasopname'
    | 'voorraadtelling'
    | 'debiteuren'
    | 'overlopende_posten'
    | 'afschrijvingen'
    | 'resultaatbestemming';

/** The label of each point, under its key in the strings of the checklist. */
const LABELS: Record<Item, keyof Messages['jaarstukken']['checks']> = {
    kasopname: 'kas',
    voorraadtelling: 'voorraad',
    debiteuren: 'debiteuren',
    overlopende_posten: 'overlopend',
    afschrijvingen: 'afschrijvingen',
    resultaatbestemming: 'resultaatbestemming',
};

interface Props {
    boekjaar: { id: number; label: string; end: string; state: 'open' | 'afgesloten' | 'vastgesteld' };
    checklist: {
        items: { item: Item; ticked: boolean }[];
        /** The bank lines of the boekjaar that wait in Te verwerken; closing refuses while there are any. */
        teVerwerken: number;
        /** The saldo of the debiteuren at the end of the boekjaar, debit positive. */
        debiteuren: number;
    };
    /** Each kas that is on, with the date of its last count in the boekjaar. */
    kassen: { name: string; lastCount: string | null }[];
    /** The points nobody ticked. */
    open: number;
    term: { months: number; due: string; extension: { until: string; alvOn: string } | null };
    /** The grondslagen of the toelichting: the penningmeester's text or OpenCash's sentence. */
    grondslagen: string;
    bestemming: Bestemming;
    canEdit: boolean;
    errors: Record<string, string>;
}

/** OpenCash's proposal for the resultaatbestemming, or the booked entry. */
interface Bestemming {
    /** The result of the boekjaar, a profit positive. */
    result: number;
    lines: { account: number; name: string; added: number; withdrawn: number }[];
    /** The algemene reserve, which takes the rest; null when the chart has none. */
    restTo: string | null;
    entry: number | null;
}

const PAGE = '/jaarafsluiting';

/** Walks the year end of a boekjaar: the checklist people tick, the term of the jaarstukken and the closing. */
export default function Show({
    boekjaar,
    checklist,
    kassen,
    open,
    term,
    grondslagen,
    bestemming,
    canEdit,
    errors,
}: Props) {
    const t = useMessages();
    const j = t.jaarafsluiting;
    const s = t.jaarstukken;
    const { date, money } = useFormat();
    const editable = canEdit && boekjaar.state === 'open';
    const error = (field: string) => errors[field] && validationMessage(t, errors[field]);
    const links: Partial<Record<Item, string>> = {
        kasopname: '/boekingen/kas',
        debiteuren: `/rapporten/grootboek?boekjaar=${boekjaar.id}`,
        afschrijvingen: '/vaste-activa',
    };

    return (
        <Page
            title={j.title(boekjaar.label)}
            action={editable && <CloseYear boekjaar={boekjaar} open={open} errors={errors} />}
        >
            {errors.boekjaar && (
                <p role="alert" className="text-sm text-destructive">
                    {error('boekjaar')}
                </p>
            )}
            <Alert variant={canEdit ? 'attention' : 'default'}>
                <CalendarClockIcon />
                <AlertTitle>{j.due(date(term.due))}</AlertTitle>
                <AlertDescription>
                    {term.extension ? j.extended(date(term.extension.alvOn)) : j.dueWhy(term.months)}
                </AlertDescription>
                {canEdit && (
                    <AlertAction>
                        <TermDialog boekjaar={boekjaar.id} term={term} errors={errors} />
                    </AlertAction>
                )}
            </Alert>
            <Card className="max-w-2xl">
                <CardHeader>
                    <CardTitle>
                        <h2>{s.checklist}</h2>
                    </CardTitle>
                </CardHeader>
                <CardContent className="flex flex-col gap-3">
                    {boekjaar.state !== 'open' && <p className="text-sm text-muted-foreground">{j.closed}</p>}
                    <div className="flex items-center gap-3">
                        <span className="flex-1 text-sm">{s.checks.teVerwerken}</span>
                        <Badge variant={checklist.teVerwerken === 0 ? 'secondary' : 'outline'}>
                            {j.teVerwerken(checklist.teVerwerken)}
                        </Badge>
                        <Link
                            href="/te-verwerken"
                            aria-label={`${j.go}: ${s.checks.teVerwerken}`}
                            className={buttonVariants({ variant: 'ghost', size: 'icon' })}
                        >
                            <ChevronRightIcon />
                        </Link>
                    </div>
                    {checklist.items.map(({ item, ticked }) => {
                        const label = s.checks[LABELS[item]];
                        const href = links[item];
                        return (
                            <div key={item} className="flex flex-wrap items-center gap-x-3 gap-y-1">
                                <Field orientation="horizontal" className="flex-1">
                                    <Checkbox
                                        id={`check-${item}`}
                                        checked={ticked}
                                        disabled={!editable}
                                        onCheckedChange={(checked) =>
                                            router.put(
                                                `${PAGE}/${boekjaar.id}/checklist/${item}`,
                                                { ticked: checked === true },
                                                { preserveScroll: true },
                                            )
                                        }
                                    />
                                    <FieldLabel htmlFor={`check-${item}`} className="font-normal">
                                        {label}
                                    </FieldLabel>
                                </Field>
                                {item === 'kasopname' && kassen.length > 0 && (
                                    <div className="order-last flex basis-full flex-wrap gap-1 pl-7">
                                        {kassen.map((kas) => (
                                            <Badge key={kas.name} variant="outline">
                                                {kas.lastCount
                                                    ? j.kasCounted(kas.name, date(kas.lastCount))
                                                    : j.kasNotCounted(kas.name)}
                                            </Badge>
                                        ))}
                                    </div>
                                )}
                                {item === 'debiteuren' && checklist.debiteuren !== 0 && (
                                    <Badge variant="outline">{j.debiteuren(money(checklist.debiteuren))}</Badge>
                                )}
                                {href && (
                                    <Link
                                        href={href}
                                        aria-label={`${j.go}: ${label}`}
                                        className={buttonVariants({ variant: 'ghost', size: 'icon' })}
                                    >
                                        <ChevronRightIcon />
                                    </Link>
                                )}
                            </div>
                        );
                    })}
                </CardContent>
            </Card>
            <BestemmingCard
                boekjaar={boekjaar}
                bestemming={bestemming}
                editable={editable}
                error={error('bestemming')}
            />
            <Card className="max-w-2xl">
                <CardHeader>
                    <CardTitle>
                        <h2>{t.navigation.alvOverzicht}</h2>
                    </CardTitle>
                    <CardDescription>{s.sign}</CardDescription>
                    <CardAction>
                        <ExportMenu
                            href={`/rapporten/alv-overzicht?boekjaar=${boekjaar.id}`}
                            formats={['pdf', 'xlsx']}
                        />
                    </CardAction>
                </CardHeader>
                <CardContent className="flex flex-col gap-2">
                    <div className="flex items-center justify-between gap-3">
                        <h3 className="text-sm font-medium">{j.grondslagen}</h3>
                        {canEdit && <GrondslagenDialog grondslagen={grondslagen} errors={errors} />}
                    </div>
                    <p className="text-sm whitespace-pre-line text-muted-foreground">{grondslagen}</p>
                </CardContent>
            </Card>
        </Page>
    );
}

/**
 * The resultaatbestemming: per bestemmingsreserve an addition and a withdrawal the penningmeester
 * may change, booked as one entry on the last day of the boekjaar; the rest goes to the algemene reserve.
 */
function BestemmingCard({
    boekjaar,
    bestemming,
    editable,
    error,
}: {
    boekjaar: Props['boekjaar'];
    bestemming: Bestemming;
    editable: boolean;
    error: string | false | undefined;
}) {
    const t = useMessages();
    const j = t.jaarafsluiting;
    const { money, signed } = useFormat();
    const form = useForm({
        added: Object.fromEntries(bestemming.lines.map((line) => [String(line.account), line.added])),
        withdrawn: Object.fromEntries(bestemming.lines.map((line) => [String(line.account), line.withdrawn])),
    } as { added: Record<string, number | null>; withdrawn: Record<string, number | null> });
    const booked = bestemming.entry !== null;

    return (
        <Card className="max-w-2xl">
            <CardHeader>
                <CardTitle>
                    <h2>{j.bestemming}</h2>
                </CardTitle>
            </CardHeader>
            <CardContent>
                <form
                    className="flex flex-col gap-4"
                    onSubmit={(event) => {
                        event.preventDefault();
                        form.post(`${PAGE}/${boekjaar.id}/resultaatbestemming`, { preserveScroll: true });
                    }}
                >
                    <p className="flex justify-between text-sm">
                        <span>{j.result(boekjaar.label)}</span>
                        <span className="tabular-nums">{signed(bestemming.result)}</span>
                    </p>
                    {booked ? (
                        <Link href={`/boekingen/${bestemming.entry}`} className="text-sm underline underline-offset-4">
                            {j.bestemmingBooked}
                        </Link>
                    ) : (
                        <>
                            {editable ? (
                                bestemming.lines.map((line) => {
                                    const key = String(line.account);
                                    return (
                                        <div key={key} className="grid gap-3 sm:grid-cols-2">
                                            <AmountInput
                                                label={j.kinds.toevoeging(line.name)}
                                                defaultCents={line.added}
                                                onCents={(cents) =>
                                                    form.setData('added', { ...form.data.added, [key]: cents })
                                                }
                                            />
                                            <AmountInput
                                                label={j.kinds.onttrekking(line.name)}
                                                defaultCents={line.withdrawn}
                                                onCents={(cents) =>
                                                    form.setData('withdrawn', { ...form.data.withdrawn, [key]: cents })
                                                }
                                            />
                                        </div>
                                    );
                                })
                            ) : (
                                <ul className="flex flex-col gap-1 text-sm">
                                    {bestemming.lines
                                        .flatMap((line) => [
                                            { label: j.kinds.toevoeging(line.name), cents: line.added },
                                            { label: j.kinds.onttrekking(line.name), cents: line.withdrawn },
                                        ])
                                        .filter((line) => line.cents !== 0)
                                        .map((line) => (
                                            <li key={line.label} className="flex justify-between">
                                                <span>{line.label}</span>
                                                <span className="tabular-nums">{money(line.cents)}</span>
                                            </li>
                                        ))}
                                </ul>
                            )}
                            {bestemming.restTo && (
                                <p className="text-sm text-muted-foreground">{j.rest(bestemming.restTo)}</p>
                            )}
                            {error && (
                                <p role="alert" className="text-sm text-destructive">
                                    {error}
                                </p>
                            )}
                            {editable && (
                                <Button type="submit" className="self-start" disabled={form.processing}>
                                    {j.bestemmingSubmit}
                                </Button>
                            )}
                        </>
                    )}
                </form>
            </CardContent>
        </Card>
    );
}

/** Closes the boekjaar; open checklist points and a Mollie difference warn and ask a reason. */
function CloseYear({
    boekjaar,
    open,
    errors,
}: {
    boekjaar: Props['boekjaar'];
    open: number;
    errors: Record<string, string>;
}) {
    const t = useMessages();
    const j = t.jaarafsluiting;
    const [shown, setShown] = useState(false);
    const fields = useRef<HTMLDivElement>(null);
    // Open points, or a Mollie warning the server returned, ask why the boekjaar closes anyway.
    const askReason = open > 0 || errors.reason !== undefined;

    return (
        <AlertDialog open={shown} onOpenChange={setShown}>
            <AlertDialogTrigger render={<Button variant="outline" />}>{j.close}</AlertDialogTrigger>
            <AlertDialogContent>
                <AlertDialogHeader>
                    <AlertDialogTitle>{j.closeTitle(boekjaar.label)}</AlertDialogTitle>
                    <AlertDialogDescription>{j.closeLine}</AlertDialogDescription>
                </AlertDialogHeader>
                {askReason && (
                    <div ref={fields}>
                        <Field data-invalid={errors.reason ? true : undefined}>
                            <FieldLabel htmlFor="close-reason">
                                {open > 0 ? j.closeReason(open) : t.boekjaren.reason}
                            </FieldLabel>
                            <Textarea
                                id="close-reason"
                                name="reason"
                                required
                                maxLength={500}
                                aria-invalid={errors.reason ? true : undefined}
                            />
                            <FieldError>{errors.reason && validationMessage(t, errors.reason)}</FieldError>
                        </Field>
                    </div>
                )}
                <AlertDialogFooter>
                    <AlertDialogCancel>{t.common.cancel}</AlertDialogCancel>
                    <Button
                        onClick={() =>
                            router.post(
                                `/settings/boekjaren/${boekjaar.id}/afsluiting`,
                                askReason ? { reason: fields.current?.querySelector('textarea')?.value ?? '' } : {},
                                { preserveScroll: true, onSuccess: () => setShown(false) },
                            )
                        }
                    >
                        {j.close}
                    </Button>
                </AlertDialogFooter>
            </AlertDialogContent>
        </AlertDialog>
    );
}

/** Rewrites the grondslagen of the toelichting; an empty text brings OpenCash's sentence back. */
function GrondslagenDialog({ grondslagen, errors }: { grondslagen: string; errors: Record<string, string> }) {
    const t = useMessages();
    const j = t.jaarafsluiting;
    const [open, setOpen] = useState(false);
    const fields = useRef<HTMLDivElement>(null);

    return (
        <FormDialog
            trigger={
                <Button variant="ghost" size="icon-sm" aria-label={j.grondslagenEdit}>
                    <PencilIcon />
                </Button>
            }
            open={open}
            onOpenChange={setOpen}
            title={j.grondslagenEdit}
            submit={t.common.save}
            onSubmit={() =>
                router.put(
                    `${PAGE}/grondslagen`,
                    { text: fieldsOf(fields).text },
                    { preserveScroll: true, onSuccess: () => setOpen(false) },
                )
            }
        >
            <div ref={fields}>
                <Field data-invalid={errors.text ? true : undefined}>
                    <FieldLabel htmlFor="grondslagen">{j.grondslagen}</FieldLabel>
                    <Textarea id="grondslagen" name="text" rows={5} defaultValue={grondslagen} />
                    <FieldDescription>{j.grondslagenEmpty}</FieldDescription>
                    <FieldError>{errors.text && validationMessage(t, errors.text)}</FieldError>
                </Field>
            </div>
        </FormDialog>
    );
}

/** Sets the months the statuten give, or records an extension by the ALV. */
function TermDialog({
    boekjaar,
    term,
    errors,
}: {
    boekjaar: number;
    term: Props['term'];
    errors: Record<string, string>;
}) {
    const t = useMessages();
    const j = t.jaarafsluiting;
    const [open, setOpen] = useState(false);
    const fields = useRef<HTMLDivElement>(null);
    const error = (field: string) => errors[field] && validationMessage(t, errors[field]);
    const done = { preserveScroll: true, onSuccess: () => setOpen(false) };

    return (
        <FormDialog
            trigger={
                <Button variant="outline" size="sm">
                    <PencilIcon data-icon="inline-start" />
                    {j.term}
                </Button>
            }
            open={open}
            onOpenChange={setOpen}
            title={j.termTitle}
            submit={t.common.save}
            onSubmit={() => {
                const data = fieldsOf(fields);
                if (Number(data.months) !== term.months) {
                    router.put(`${PAGE}/termijn`, { months: data.months }, done);
                }
                if (data.until || data.alv_on) {
                    router.post(`${PAGE}/${boekjaar}/verlenging`, { until: data.until, alv_on: data.alv_on }, done);
                } else if (Number(data.months) === term.months) {
                    setOpen(false);
                }
            }}
        >
            <div ref={fields} className="grid gap-6">
                <Field data-invalid={errors.months ? true : undefined}>
                    <FieldLabel htmlFor="months">{j.months}</FieldLabel>
                    <Input
                        id="months"
                        name="months"
                        type="number"
                        inputMode="numeric"
                        min={1}
                        max={6}
                        required
                        defaultValue={term.months}
                    />
                    <FieldError>{error('months')}</FieldError>
                </Field>
                <p className="text-sm font-medium">{j.extendTitle}</p>
                <DatePicker name="until" label={j.until} error={error('until') || undefined} />
                <DatePicker name="alv_on" label={j.alvOn} error={error('alv_on') || undefined} />
            </div>
        </FormDialog>
    );
}
