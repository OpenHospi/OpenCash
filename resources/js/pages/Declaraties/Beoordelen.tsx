// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link } from '@inertiajs/react';
import { ChevronRightIcon, FileTextIcon, TriangleAlertIcon } from 'lucide-react';
import { useState } from 'react';

import { Page } from '@/components/page';
import { Badge } from '@/components/ui/badge';
import { buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardFooter, CardHeader, CardTitle } from '@/components/ui/card';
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
}

/** The queue of submitted declaraties: the list, and the chosen one with its receipt. */
export default function Beoordelen({ canBook, queue }: { canBook: boolean; queue: Declaratie[] }) {
    const t = useMessages();
    const d = t.declaraties;
    const format = useFormat();
    const [chosenId, setChosenId] = useState(queue[0]?.id);
    const chosen = queue.find((declaratie) => declaratie.id === chosenId);

    return (
        <Page title={t.navigation.beoordelen} crumbs={[{ label: t.navigation.declaraties, href: '/declaraties' }]}>
            {queue.length === 0 ? (
                <Empty className="border">
                    <EmptyHeader>
                        <EmptyTitle>{d.emptyQueue}</EmptyTitle>
                    </EmptyHeader>
                </Empty>
            ) : (
                <div className="grid grid-cols-1 items-start gap-6 lg:grid-cols-[minmax(0,2fr)_minmax(0,3fr)]">
                    <section aria-labelledby="queue" className="flex flex-col gap-2">
                        <h2 id="queue" className="text-sm font-medium text-muted-foreground">
                            {d.queue}
                        </h2>
                        <ItemGroup className="gap-2">
                            {queue.map((declaratie) => (
                                <Item
                                    key={declaratie.id}
                                    variant={declaratie.id === chosenId ? 'muted' : 'outline'}
                                    render={
                                        <button
                                            type="button"
                                            aria-pressed={declaratie.id === chosenId}
                                            onClick={() => setChosenId(declaratie.id)}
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
                    {chosen && (
                        <Card>
                            <CardHeader>
                                <CardTitle className="flex flex-wrap items-center gap-2">
                                    {chosen.description}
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
                            <CardContent className="grid gap-6 sm:grid-cols-2">
                                {chosen.receipt ? (
                                    <img
                                        src={chosen.receipt}
                                        alt={d.receiptOf(chosen.description)}
                                        className="w-full rounded-md border"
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
                                <dl className="grid content-start gap-3 text-sm">
                                    {[
                                        [d.person, chosen.person],
                                        [t.common.date, format.date(chosen.date)],
                                        [t.common.amount, format.money(chosen.cents)],
                                        [d.iban, chosen.iban ?? ''],
                                    ].map(([term, value]) => (
                                        <div key={term}>
                                            <dt className="text-muted-foreground">{term}</dt>
                                            <dd className="font-medium tabular-nums">{value}</dd>
                                        </div>
                                    ))}
                                </dl>
                            </CardContent>
                            <CardFooter className="flex-wrap gap-2">
                                {canBook && chosen.own && <p className="text-sm text-muted-foreground">{d.own}</p>}
                                <Link href={chosen.href} className={buttonVariants()}>
                                    {canBook && !chosen.own ? d.approveTitle : d.open(chosen.description)}
                                    <ChevronRightIcon data-icon="inline-end" />
                                </Link>
                            </CardFooter>
                        </Card>
                    )}
                </div>
            )}
        </Page>
    );
}
