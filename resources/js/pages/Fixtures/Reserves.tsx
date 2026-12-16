// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { Link } from '@inertiajs/react';
import { CircleAlertIcon, ClockIcon, InfoIcon } from 'lucide-react';

import { DatePicker } from '@/components/DatePicker';
import { ExportMenu } from '@/components/export-menu';
import { FormDialog } from '@/components/form-dialog';
import { Page } from '@/components/page';
import { Alert, AlertAction, AlertTitle } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, FieldLabel } from '@/components/ui/field';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { Textarea } from '@/components/ui/textarea';
import { useFormat, useMessages } from '@/lang';

interface Movement {
    year: string;
    begin: number;
    added: number;
    withdrawn: number;
    end: number;
}

interface Reserve {
    number: string;
    name: string;
    purpose: string;
    decided: string;
    general: boolean;
    balance: number;
    unusedSince: string | null;
    floor: { cents: number; below: boolean } | null;
    movements: Movement[];
}

/** Shows every reserve with the ALV decision behind it and its movement over all closed boekjaren. */
export default function Reserves({
    canBook,
    reserves,
    open,
}: {
    canBook: boolean;
    reserves: Reserve[];
    open: { year: string; href: string };
}) {
    const t = useMessages();
    const r = t.reserves;
    const { date, money } = useFormat();
    const general = reserves.find((reserve) => reserve.general);

    return (
        <Page
            title={t.navigation.reserves}
            action={<ExportMenu />}
            crumbs={[{ label: t.navigation.rapporten, href: '/_fixtures/rapporten/balans' }]}
        >
            <Alert>
                <InfoIcon />
                <AlertTitle>{r.open(open.year)}</AlertTitle>
                <AlertAction>
                    <Button variant="outline" size="sm" nativeButton={false} render={<Link href={open.href} />}>
                        {t.navigation.jaarafsluiting}
                    </Button>
                </AlertAction>
            </Alert>
            {reserves.map((reserve) => (
                <Card key={reserve.number}>
                    <CardHeader>
                        <CardTitle className="flex flex-wrap items-center gap-2">
                            <h2>
                                {reserve.number} {reserve.name}
                            </h2>
                            {reserve.unusedSince && (
                                <Badge variant="outline">
                                    <ClockIcon data-icon="inline-start" />
                                    {r.unused(reserve.unusedSince)}
                                </Badge>
                            )}
                            {reserve.floor && (
                                <Badge variant="outline">
                                    {reserve.floor.below && <CircleAlertIcon data-icon="inline-start" />}
                                    {reserve.floor.below
                                        ? r.below(money(reserve.floor.cents))
                                        : r.floor(money(reserve.floor.cents))}
                                </Badge>
                            )}
                        </CardTitle>
                        <CardDescription>
                            {reserve.purpose} · {r.decided(date(reserve.decided))}
                        </CardDescription>
                        {canBook && !reserve.general && general && (
                            <CardAction>
                                <Release reserve={reserve} to={general.name} />
                            </CardAction>
                        )}
                    </CardHeader>
                    <CardContent>
                        <div className="overflow-x-auto rounded-lg border">
                            <Table>
                                <TableCaption className="sr-only">{r.movement(reserve.name)}</TableCaption>
                                <TableHeader className="bg-muted">
                                    <TableRow>
                                        <TableHead scope="col">{r.year}</TableHead>
                                        <TableHead scope="col" className="hidden text-right sm:table-cell">
                                            {r.begin}
                                        </TableHead>
                                        <TableHead scope="col" className="hidden text-right md:table-cell">
                                            {r.added}
                                        </TableHead>
                                        <TableHead scope="col" className="hidden text-right md:table-cell">
                                            {r.withdrawn}
                                        </TableHead>
                                        <TableHead scope="col" className="text-right">
                                            {r.end}
                                        </TableHead>
                                    </TableRow>
                                </TableHeader>
                                <TableBody>
                                    {reserve.movements.map((row) => (
                                        <TableRow key={row.year}>
                                            <TableHead scope="row" className="font-normal tabular-nums">
                                                {row.year}
                                            </TableHead>
                                            <TableCell className="hidden text-right tabular-nums sm:table-cell">
                                                {money(row.begin)}
                                            </TableCell>
                                            <TableCell className="hidden text-right tabular-nums md:table-cell">
                                                {money(row.added)}
                                            </TableCell>
                                            <TableCell className="hidden text-right tabular-nums md:table-cell">
                                                {money(row.withdrawn)}
                                            </TableCell>
                                            <TableCell className="text-right tabular-nums">{money(row.end)}</TableCell>
                                        </TableRow>
                                    ))}
                                </TableBody>
                            </Table>
                        </div>
                    </CardContent>
                </Card>
            ))}
        </Page>
    );
}

/** Records an ALV decision to release a bestemmingsreserve; the next resultaatbestemming moves it to the algemene reserve. */
function Release({ reserve, to }: { reserve: Reserve; to: string }) {
    const t = useMessages();
    const r = t.reserves;
    const { money } = useFormat();

    return (
        <FormDialog
            trigger={
                <Button variant="outline" size="sm" aria-label={r.releaseOf(reserve.name)}>
                    {r.release}
                </Button>
            }
            title={r.releaseOf(reserve.name)}
            line={r.releaseLine(money(reserve.balance), to)}
            submit={r.releaseSubmit}
        >
            <Field>
                <FieldLabel htmlFor={`release-reason-${reserve.number}`}>{r.reason}</FieldLabel>
                <Textarea id={`release-reason-${reserve.number}`} name="reason" required />
            </Field>
            <DatePicker name="decided" label={r.decidedOn} />
        </FormDialog>
    );
}
