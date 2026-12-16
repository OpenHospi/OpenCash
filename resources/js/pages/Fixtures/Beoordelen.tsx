// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { CheckIcon, XIcon } from 'lucide-react';
import { useState } from 'react';

import receipt from './bon.svg';
import { FormDialog } from '@/components/form-dialog';
import { Page } from '@/components/page';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardFooter, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, FieldLabel } from '@/components/ui/field';
import { Item, ItemActions, ItemContent, ItemDescription, ItemGroup, ItemTitle } from '@/components/ui/item';
import { Textarea } from '@/components/ui/textarea';
import { useFormat, useMessages } from '@/lang';

interface Declaratie {
    id: number;
    date: string;
    person: string;
    description: string;
    commissie: string;
    cents: number;
    iban: string;
}

// The penningmeester's queue of submitted declaraties: the list, and the chosen one with its receipt.
export default function Beoordelen({ queue }: { queue: Declaratie[] }) {
    const t = useMessages();
    const format = useFormat();
    const [chosenId, setChosenId] = useState(queue[0]?.id);
    const chosen = queue.find((declaratie) => declaratie.id === chosenId);

    return (
        <Page
            title={t.navigation.beoordelen}
            crumbs={[{ label: t.navigation.declaraties, href: '/_fixtures/declaraties' }]}
        >
            <div className="grid grid-cols-1 items-start gap-6 lg:grid-cols-[minmax(0,2fr)_minmax(0,3fr)]">
                <section aria-labelledby="queue" className="flex flex-col gap-2">
                    <h2 id="queue" className="text-sm font-medium text-muted-foreground">
                        {t.declaraties.queue}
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
                                    <ItemDescription>
                                        {declaratie.person} · {declaratie.commissie}
                                    </ItemDescription>
                                </ItemContent>
                                <ItemActions className="tabular-nums">{format.money(declaratie.cents)}</ItemActions>
                            </Item>
                        ))}
                    </ItemGroup>
                </section>
                {chosen && (
                    <Card>
                        <CardHeader>
                            <CardTitle>{chosen.description}</CardTitle>
                        </CardHeader>
                        <CardContent className="grid gap-6 sm:grid-cols-2">
                            <img
                                src={receipt}
                                alt={t.declaraties.receiptOf(chosen.description)}
                                className="w-full rounded-md border"
                            />
                            <dl className="grid content-start gap-3 text-sm">
                                {[
                                    [t.declaraties.person, chosen.person],
                                    [t.common.date, format.date(chosen.date)],
                                    [t.common.commissie, chosen.commissie],
                                    [t.common.amount, format.money(chosen.cents)],
                                    [t.declaraties.iban, chosen.iban],
                                ].map(([term, value]) => (
                                    <div key={term}>
                                        <dt className="text-muted-foreground">{term}</dt>
                                        <dd className="font-medium tabular-nums">{value}</dd>
                                    </div>
                                ))}
                            </dl>
                        </CardContent>
                        <CardFooter className="flex-wrap gap-2">
                            <Button>
                                <CheckIcon data-icon="inline-start" />
                                {t.declaraties.approve}
                            </Button>
                            <FormDialog
                                trigger={
                                    <Button variant="outline">
                                        <XIcon data-icon="inline-start" />
                                        {t.declaraties.reject}
                                    </Button>
                                }
                                title={t.declaraties.rejectTitle}
                                submit={t.declaraties.reject}
                            >
                                <Field>
                                    <FieldLabel htmlFor="reject-reason">{t.declaraties.reason}</FieldLabel>
                                    <Textarea id="reject-reason" required />
                                </Field>
                            </FormDialog>
                        </CardFooter>
                    </Card>
                )}
            </div>
        </Page>
    );
}
