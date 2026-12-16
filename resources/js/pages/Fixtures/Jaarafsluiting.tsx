// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { Link } from '@inertiajs/react';
import { CalendarClockIcon, ChevronRightIcon, DownloadIcon, PlusIcon } from 'lucide-react';

import { Page } from '@/components/page';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import {
    AlertDialog,
    AlertDialogAction,
    AlertDialogCancel,
    AlertDialogContent,
    AlertDialogDescription,
    AlertDialogFooter,
    AlertDialogHeader,
    AlertDialogTitle,
    AlertDialogTrigger,
} from '@/components/ui/alert-dialog';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox } from '@/components/ui/checkbox';
import { Field, FieldLabel } from '@/components/ui/field';
import { Textarea } from '@/components/ui/textarea';
import { Item, ItemActions, ItemContent, ItemDescription, ItemGroup, ItemTitle } from '@/components/ui/item';
import { useFormat, useMessages } from '@/lang';
import type { Messages } from '@/lang/nl';

interface Check {
    key: keyof Messages['jaarstukken']['checks'];
    done: boolean;
    count?: number;
    href: string | null;
}
interface Accrual {
    kind: 'ontvangen' | 'betalen';
    description: string;
    account: string;
    cents: number;
    entry: string | null;
}

/** Walks the year end as one piece of work: the checklist people tick, the accruals, and the jaarstukken to print and sign. */
export default function Jaarafsluiting({
    canBook,
    boekjaar,
    checks,
    accruals,
}: {
    canBook: boolean;
    boekjaar: { year: string; end: string; deadline: string };
    checks: Check[];
    accruals: Accrual[];
}) {
    const t = useMessages();
    const j = t.jaarafsluiting;
    const s = t.jaarstukken;
    const { date, money } = useFormat();
    const documents = [
        { name: s.balans, optional: false },
        { name: s.resultaat, optional: false },
        { name: s.bestuursverslag, optional: false },
        { name: s.kascommissie, optional: true },
    ];

    return (
        <Page
            title={j.title(boekjaar.year)}
            action={canBook && <CloseYear year={boekjaar.year} open={checks.filter((check) => !check.done).length} />}
        >
            <Alert>
                <CalendarClockIcon />
                <AlertTitle>{s.deadline(date(boekjaar.deadline))}</AlertTitle>
                <AlertDescription>{s.deadlineWhy}</AlertDescription>
            </Alert>
            <div className="grid grid-cols-1 items-start gap-6 xl:grid-cols-2">
                <Card>
                    <CardHeader>
                        <CardTitle>{s.checklist}</CardTitle>
                    </CardHeader>
                    <CardContent className="flex flex-col gap-3">
                        {checks.map((check) => (
                            <div key={check.key} className="flex items-center gap-3">
                                <Field orientation="horizontal" className="flex-1">
                                    <Checkbox
                                        id={`check-${check.key}`}
                                        defaultChecked={check.done}
                                        disabled={!canBook}
                                    />
                                    <FieldLabel htmlFor={`check-${check.key}`} className="font-normal">
                                        {s.checks[check.key]}
                                    </FieldLabel>
                                </Field>
                                {check.count !== undefined && <Badge variant="outline">{j.open(check.count)}</Badge>}
                                {check.href && (
                                    <Button
                                        variant="ghost"
                                        size="icon"
                                        nativeButton={false}
                                        render={
                                            <Link href={check.href} aria-label={`${j.go}: ${s.checks[check.key]}`} />
                                        }
                                    >
                                        <ChevronRightIcon />
                                    </Button>
                                )}
                            </div>
                        ))}
                        <Button
                            variant="link"
                            className="self-start px-0"
                            nativeButton={false}
                            render={<Link href="/_fixtures/beginbalans" />}
                        >
                            {t.navigation.beginbalans}
                        </Button>
                    </CardContent>
                </Card>
                <Card>
                    <CardHeader>
                        <CardTitle>{j.accruals}</CardTitle>
                    </CardHeader>
                    <CardContent className="flex flex-col gap-4">
                        <ItemGroup className="gap-2">
                            {accruals.map((accrual) => (
                                <Item key={accrual.description} variant="outline" size="sm">
                                    <ItemContent>
                                        <ItemTitle>
                                            {accrual.description}
                                            <Badge variant="secondary">
                                                {accrual.kind === 'ontvangen' ? j.ontvangen : j.betalen}
                                            </Badge>
                                        </ItemTitle>
                                        <ItemDescription>
                                            {accrual.account} · {accrual.entry ? j.booked(accrual.entry) : j.notBooked}
                                        </ItemDescription>
                                    </ItemContent>
                                    <ItemActions className="tabular-nums">{money(accrual.cents)}</ItemActions>
                                </Item>
                            ))}
                        </ItemGroup>
                        {canBook && (
                            <div className="flex flex-wrap gap-2">
                                <Button
                                    variant="outline"
                                    size="sm"
                                    nativeButton={false}
                                    render={<Link href="/_fixtures/boekingen/nieuw?soort=memoriaal" />}
                                >
                                    <PlusIcon data-icon="inline-start" />
                                    {j.addOntvangen}
                                </Button>
                                <Button
                                    variant="outline"
                                    size="sm"
                                    nativeButton={false}
                                    render={<Link href="/_fixtures/boekingen/nieuw?soort=memoriaal" />}
                                >
                                    <PlusIcon data-icon="inline-start" />
                                    {j.addBetalen}
                                </Button>
                            </div>
                        )}
                    </CardContent>
                </Card>
                <Card className="xl:col-span-2">
                    <CardHeader>
                        <CardTitle>{t.navigation.jaarstukken}</CardTitle>
                        <CardDescription>{s.sign}</CardDescription>
                    </CardHeader>
                    <CardContent>
                        <ItemGroup className="gap-2">
                            {documents.map((document) => (
                                <Item key={document.name} variant="outline" size="sm">
                                    <ItemContent>
                                        <ItemTitle>
                                            {document.name}
                                            {document.optional && <Badge variant="outline">{s.optional}</Badge>}
                                        </ItemTitle>
                                    </ItemContent>
                                    <ItemActions>
                                        <Button variant="outline" size="sm" aria-label={s.downloadOf(document.name)}>
                                            <DownloadIcon data-icon="inline-start" />
                                            {s.download}
                                        </Button>
                                    </ItemActions>
                                </Item>
                            ))}
                        </ItemGroup>
                    </CardContent>
                </Card>
            </div>
        </Page>
    );
}

/** Closes the boekjaar; open checklist points warn and ask for a reason, they never block. */
function CloseYear({ year, open }: { year: string; open: number }) {
    const j = useMessages().jaarafsluiting;
    const common = useMessages().common;

    return (
        <AlertDialog>
            <AlertDialogTrigger render={<Button variant="outline" />}>{j.close}</AlertDialogTrigger>
            <AlertDialogContent>
                <form onSubmit={(event) => event.preventDefault()} className="grid gap-4">
                    <AlertDialogHeader>
                        <AlertDialogTitle>{j.closeTitle(year)}</AlertDialogTitle>
                        <AlertDialogDescription>{j.closeLine}</AlertDialogDescription>
                    </AlertDialogHeader>
                    {open > 0 && (
                        <Field>
                            <FieldLabel htmlFor="close-reason">{j.closeReason(open)}</FieldLabel>
                            <Textarea id="close-reason" required />
                        </Field>
                    )}
                    <AlertDialogFooter>
                        <AlertDialogCancel>{common.cancel}</AlertDialogCancel>
                        <AlertDialogAction type="submit">{j.close}</AlertDialogAction>
                    </AlertDialogFooter>
                </form>
            </AlertDialogContent>
        </AlertDialog>
    );
}
