// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link } from '@inertiajs/react';
import { ArrowLeftIcon, FileTextIcon, TriangleAlertIcon } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';

import { type Assessment, type Choices, DeclaratieReview, reviewForm, type Step } from '@/components/declaratie-review';
import { Hint } from '@/components/hint';
import { Page } from '@/components/page';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Empty, EmptyHeader, EmptyMedia, EmptyTitle } from '@/components/ui/empty';
import { Item, ItemActions, ItemContent, ItemDescription, ItemGroup, ItemTitle } from '@/components/ui/item';
import { useFormat, useMessages } from '@/lang';

interface Declaratie {
    id: number;
    href: string;
    date: string;
    person: string;
    description: string;
    cents: number;
    iban: string | null;
    newIban: boolean;
    /** The member handed it in past the deadline, with a reason. */
    late: boolean;
    /** The signed-in penningmeester's own declaratie, which a second person decides on. */
    own: boolean;
    /** The first preview page of the receipt. */
    receipt: string | null;
    /** What its review needs; null for the own declaratie and for whoever only reads. */
    assessment: Assessment | null;
}

/** A key that a field, a menu or a dialog needs for itself. */
function typing(target: EventTarget | null) {
    return (
        target instanceof HTMLElement &&
        (target.isContentEditable ||
            target.closest(
                'input, textarea, select, [role="combobox"], [role="listbox"], [role="menu"], [role="dialog"]',
            ) !== null)
    );
}

/**
 * The queue of submitted declaraties: the list, and the chosen one with its receipt and its review.
 * On a phone the list and the chosen one are two screens.
 */
export default function Beoordelen({
    choices,
    queue,
    step: initial,
}: {
    choices: Choices | null;
    queue: Declaratie[];
    /** The step the first declaratie opens on, for the manual's screenshots. */
    step?: string;
}) {
    const t = useMessages();
    const d = t.declaraties;
    const format = useFormat();
    const [chosenId, setChosenId] = useState<number | undefined>(queue[0]?.id);
    const [index, setIndex] = useState(0);
    const [step, setStep] = useState<Step>(
        initial === 'goedkeuren' ? 'approve' : initial === 'afwijzen' ? 'reject' : 'decide',
    );
    // On a phone the chosen declaratie fills the screen in place of the list.
    const [opened, setOpened] = useState(false);
    const heading = useRef<HTMLHeadingElement>(null);
    const moved = useRef(false);
    const chosen = queue.find((declaratie) => declaratie.id === chosenId) ?? queue[Math.min(index, queue.length - 1)];
    const at = chosen ? queue.indexOf(chosen) : -1;
    const review = choices && chosen?.assessment ? { choices, assessment: chosen.assessment } : null;

    const choose = (position: number) => {
        const next = queue[position];
        if (!next) return;
        setChosenId(next.id);
        setIndex(position);
        setStep('decide');
    };

    useEffect(() => {
        if (moved.current) {
            moved.current = false;
            heading.current?.focus();
        }
    }, [chosen?.id]);

    useEffect(() => {
        if (!choices) return;
        const onKey = (event: KeyboardEvent) => {
            if (event.defaultPrevented || event.metaKey || event.ctrlKey || event.altKey || typing(event.target)) {
                return;
            }
            const key = event.key.toLowerCase();
            if (key === 'arrowdown' || key === 'arrowup') {
                event.preventDefault();
                moved.current = true;
                choose(at + (key === 'arrowdown' ? 1 : -1));
            } else if (key === 'escape' && step !== 'decide') {
                setStep('decide');
            } else if (review && key === 'g') {
                setStep('approve');
            } else if (review && key === 'a') {
                setStep('reject');
            } else if (
                key === 'enter' &&
                chosen &&
                step !== 'decide' &&
                !(event.target instanceof HTMLButtonElement || event.target instanceof HTMLAnchorElement)
            ) {
                event.preventDefault();
                const form = document.getElementById(reviewForm(chosen.id));
                if (form instanceof HTMLFormElement) form.requestSubmit();
            }
        };
        window.addEventListener('keydown', onKey);
        return () => window.removeEventListener('keydown', onKey);
    });

    return (
        <Page
            title={t.navigation.beoordelen}
            crumbs={[{ label: t.navigation.declaraties, href: '/declaraties' }]}
            action={choices && queue.length > 0 && <Hint text={`${d.shortcuts}: ${d.shortcutsLine}`} />}
        >
            {!chosen ? (
                <Empty className="border">
                    <EmptyHeader>
                        <EmptyTitle>{d.emptyQueue}</EmptyTitle>
                    </EmptyHeader>
                </Empty>
            ) : (
                <div className="grid grid-cols-1 items-start gap-6 lg:grid-cols-[minmax(0,2fr)_minmax(0,5fr)]">
                    <section
                        aria-labelledby="queue"
                        className={opened ? 'flex flex-col gap-2 max-lg:hidden' : 'flex flex-col gap-2'}
                    >
                        <h2 id="queue" className="text-sm font-medium text-muted-foreground">
                            {d.queue}
                        </h2>
                        <ItemGroup className="gap-2">
                            {queue.map((declaratie, position) => (
                                <Item
                                    key={declaratie.id}
                                    variant={declaratie.id === chosen.id ? 'muted' : 'outline'}
                                    render={
                                        <button
                                            type="button"
                                            aria-pressed={declaratie.id === chosen.id}
                                            onClick={() => {
                                                choose(position);
                                                setOpened(true);
                                            }}
                                        />
                                    }
                                    className="text-left"
                                >
                                    <ItemContent>
                                        <ItemTitle>{declaratie.description}</ItemTitle>
                                        <ItemDescription>{declaratie.person}</ItemDescription>
                                    </ItemContent>
                                    <ItemActions className="tabular-nums">{format.money(declaratie.cents)}</ItemActions>
                                </Item>
                            ))}
                        </ItemGroup>
                    </section>
                    <Card className={opened ? undefined : 'max-lg:hidden'}>
                        <CardHeader className="gap-3">
                            <Button
                                variant="ghost"
                                size="sm"
                                className="w-fit lg:hidden"
                                onClick={() => setOpened(false)}
                            >
                                <ArrowLeftIcon data-icon="inline-start" />
                                {d.backToQueue}
                            </Button>
                            <CardTitle className="flex flex-wrap items-center gap-2">
                                <h2 ref={heading} tabIndex={-1} className="outline-none">
                                    <Link href={chosen.href} className="hover:underline">
                                        {chosen.description}
                                    </Link>
                                </h2>
                                {chosen.late && (
                                    <Badge variant="outline">
                                        <TriangleAlertIcon />
                                        {d.late}
                                    </Badge>
                                )}
                                {chosen.newIban && (
                                    <Badge variant="outline">
                                        <TriangleAlertIcon />
                                        {d.newIban}
                                    </Badge>
                                )}
                            </CardTitle>
                        </CardHeader>
                        <CardContent className="grid items-start gap-6 md:grid-cols-2">
                            {chosen.receipt ? (
                                <img
                                    src={chosen.receipt}
                                    alt={d.receiptOf(chosen.description)}
                                    className="w-full rounded-md border md:sticky md:top-4"
                                />
                            ) : (
                                <Empty>
                                    <EmptyHeader>
                                        <EmptyMedia variant="icon">
                                            <FileTextIcon />
                                        </EmptyMedia>
                                        <EmptyTitle>{d.noReceipt}</EmptyTitle>
                                    </EmptyHeader>
                                </Empty>
                            )}
                            <div className="flex flex-col gap-6">
                                <dl className="grid grid-cols-2 content-start gap-3 text-sm">
                                    {[
                                        [d.person, chosen.person],
                                        [t.common.date, format.date(chosen.date)],
                                        [t.common.amount, format.money(chosen.cents)],
                                        [d.iban, chosen.iban ?? ''],
                                    ].map(([term, value]) => (
                                        // An IBAN never breaks, so it takes a row of its own.
                                        <div key={term} className={term === d.iban ? 'col-span-2' : undefined}>
                                            <dt className="text-muted-foreground">{term}</dt>
                                            <dd className="font-medium whitespace-nowrap tabular-nums">{value}</dd>
                                        </div>
                                    ))}
                                </dl>
                                {review ? (
                                    <DeclaratieReview
                                        key={chosen.id}
                                        id={chosen.id}
                                        total={chosen.cents}
                                        choices={review.choices}
                                        assessment={review.assessment}
                                        step={step}
                                        onStep={setStep}
                                        onDone={() => {
                                            // The decided one leaves the queue, so its place holds the next.
                                            moved.current = true;
                                            setChosenId(undefined);
                                            setIndex(at);
                                            setStep('decide');
                                        }}
                                    />
                                ) : (
                                    choices && chosen.own && <p className="text-sm text-muted-foreground">{d.own}</p>
                                )}
                            </div>
                        </CardContent>
                    </Card>
                    <p aria-live="polite" className="sr-only">
                        {d.showing(chosen.description, chosen.person)}
                    </p>
                </div>
            )}
        </Page>
    );
}
