// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, router } from '@inertiajs/react';
import { ClockIcon, TriangleAlertIcon } from 'lucide-react';

import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Field, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { useMessages, validationMessage } from '@/lang';
import type { Messages } from '@/lang/nl';
import { useForm } from '@/lib/form';

const LOOKUP = '/settings/vereniging/kvk-nummer';

/** A number free.bedrijfsdata.nl knows, with the name and place it lists, before the bestuur asks for it. */
export interface KvkLookedUp {
    number: string;
    check: keyof Messages['vereniging']['kvkStates'];
    name: string | null;
    city: string | null;
}

interface Props {
    /** The vereniging's own name, shown beside the registered one. */
    name: string;
    canAsk: boolean;
    lookedUp: KvkLookedUp | null;
    asked: { number: string } | null;
    rejected: { number: string; reason: string } | null;
}

/**
 * Lets the bestuur of a vereniging without a KvK number ask for it once: look it up, compare the
 * registered name and place with the own name, and ask the OpenCash team, which approves it.
 */
export function KvkNumberRequest({ name, canAsk, lookedUp, asked, rejected }: Props) {
    const t = useMessages();
    const v = t.vereniging;
    const form = useForm({ kvk: '' });
    const error = form.errors.kvk;

    if (asked) {
        return (
            <Alert>
                <ClockIcon />
                <AlertDescription>{v.kvkAsked(asked.number)}</AlertDescription>
            </Alert>
        );
    }
    if (!canAsk) return null;

    return (
        <section aria-labelledby="kvk-add" className="flex flex-col gap-4">
            <h2 id="kvk-add" className="font-medium">
                {v.kvkAdd}
            </h2>
            {rejected && !lookedUp && (
                <Alert variant="destructive">
                    <TriangleAlertIcon />
                    <AlertTitle>{v.kvkRejected(rejected.number)}</AlertTitle>
                    <AlertDescription className="whitespace-pre-line">{rejected.reason}</AlertDescription>
                </Alert>
            )}
            {lookedUp ? (
                <Confirm name={name} lookedUp={lookedUp} />
            ) : (
                <form
                    onSubmit={(event) => {
                        event.preventDefault();
                        form.post(LOOKUP, { preserveScroll: true });
                    }}
                >
                    <FieldGroup>
                        <Field data-invalid={error ? true : undefined}>
                            <FieldLabel htmlFor="kvk-add-number">{v.kvk}</FieldLabel>
                            <div className="flex flex-wrap gap-2">
                                <Input
                                    id="kvk-add-number"
                                    value={form.data.kvk}
                                    onChange={(event) => form.setData('kvk', event.target.value.trim())}
                                    inputMode="numeric"
                                    pattern="[0-9]{8}"
                                    maxLength={8}
                                    required
                                    className="max-w-56 tabular-nums"
                                    aria-invalid={error ? true : undefined}
                                />
                                <Button type="submit" variant="outline" disabled={form.processing}>
                                    {v.kvkLookup}
                                </Button>
                            </div>
                            <FieldError>
                                {error && validationMessage(t, error)}
                                {error === 'kvkInUse' && (
                                    <>
                                        {' '}
                                        {v.kvkTakeover}{' '}
                                        <Link href="/overname" className="underline underline-offset-4">
                                            {t.takeover.title}
                                        </Link>
                                    </>
                                )}
                            </FieldError>
                        </Field>
                    </FieldGroup>
                </form>
            )}
        </section>
    );
}

/** Shows the registered name and place beside the vereniging's own name before the bestuur asks. */
function Confirm({ name, lookedUp }: { name: string; lookedUp: KvkLookedUp }) {
    const t = useMessages();
    const v = t.vereniging;
    const form = useForm({ kvk: lookedUp.number });
    const error = form.errors.kvk;

    return (
        <div className="flex flex-col gap-4">
            <dl className="grid gap-x-6 gap-y-2 text-sm sm:grid-cols-[max-content_1fr]">
                <dt className="text-muted-foreground">{v.kvk}</dt>
                <dd className="tabular-nums">{lookedUp.number}</dd>
                <dt className="text-muted-foreground">{v.name}</dt>
                <dd>{name}</dd>
                <dt className="text-muted-foreground">{v.kvkRegistered}</dt>
                <dd>
                    {[lookedUp.name, lookedUp.city].filter(Boolean).join(', ')}
                    <div className="text-muted-foreground">{v.kvkStates[lookedUp.check]}</div>
                </dd>
            </dl>
            {error && (
                <p role="alert" className="text-sm text-destructive">
                    {validationMessage(t, error)}
                </p>
            )}
            <div className="flex flex-wrap gap-2">
                <Button
                    disabled={form.processing}
                    onClick={() => form.post(`${LOOKUP}/aanvraag`, { preserveScroll: true })}
                >
                    {v.kvkAsk}
                </Button>
                <Button variant="ghost" onClick={() => router.delete(LOOKUP, { preserveScroll: true })}>
                    {v.kvkCancel}
                </Button>
            </div>
        </div>
    );
}
