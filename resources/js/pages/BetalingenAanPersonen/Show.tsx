// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router, usePage } from '@inertiajs/react';
import { CircleAlertIcon, InfoIcon } from 'lucide-react';

import { ExportMenu } from '@/components/export-menu';
import { Page } from '@/components/page';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Field, FieldLabel } from '@/components/ui/field';
import {
    Table,
    TableBody,
    TableCaption,
    TableCell,
    TableFooter,
    TableHead,
    TableHeader,
    TableRow,
} from '@/components/ui/table';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip';
import { useFormat, useMessages } from '@/lang';
import {
    type Kind,
    LimitBadges,
    LimitNotes,
    type Limits,
    REGISTER,
    sources,
    useMonths,
} from '@/components/vrijwilligersregeling';

type Warning =
    | { kind: 'unknown' | 'overYear' | 'near' }
    | { kind: 'overMonth'; month: number }
    | { kind: 'hourly'; paidOn: string; centsPerHour: number; norm: number };

interface Props {
    canEdit: boolean;
    person: { id: number; name: string; adult: boolean; member: boolean };
    year: number;
    limits: Limits;
    notEligible: boolean;
    months: number[];
    total: number;
    warnings: Warning[];
    payments: {
        id: number;
        date: string;
        cents: number;
        firstMonth: string;
        lastMonth: string;
        kind: Kind;
        minutes: number | null;
    }[];
}

/**
 * Shows one person's calendar year month by month against the limits of that year, with their
 * source, the warnings and, above a limit, what to do next.
 */
export default function Show({ canEdit, person, year, limits, notEligible, months, total, warnings, payments }: Props) {
    const t = useMessages();
    const p = t.personen;
    const { date, money } = useFormat();
    const { locale } = usePage().props;
    const monthName = new Intl.DateTimeFormat(locale, { month: 'long', timeZone: 'UTC' });
    const nameOf = (month: number) => monthName.format(new Date(Date.UTC(year, month - 1, 1)));
    const covers = useMonths();
    const source = sources(limits);
    const over = warnings.some((warning) => warning.kind === 'overYear' || warning.kind === 'overMonth');
    const text = (warning: Warning) => {
        switch (warning.kind) {
            case 'overMonth':
                return p.warnings.overMonth(nameOf(warning.month));
            case 'hourly':
                return p.warnings.hourly(date(warning.paidOn), money(warning.centsPerHour), money(warning.norm));
            default:
                return p.warnings[warning.kind];
        }
    };
    const page = `${REGISTER}/personen/${person.id}`;

    return (
        <Page
            title={person.name}
            personal
            crumbs={[
                { label: t.navigation.declaraties, href: '/declaraties' },
                { label: t.navigation.betalingenAanPersonen, href: `${REGISTER}?jaar=${year}` },
            ]}
            action={<ExportMenu href={`${page}?jaar=${year}`} />}
            filters={
                <Field orientation="horizontal" className="w-auto">
                    <Checkbox
                        id="adult"
                        checked={person.adult}
                        disabled={!canEdit}
                        onCheckedChange={(checked) =>
                            router.put(page, { year, adult: checked === true }, { preserveScroll: true })
                        }
                    />
                    <FieldLabel htmlFor="adult" className="font-normal">
                        {p.adultIn(year)}
                    </FieldLabel>
                </Field>
            }
        >
            <LimitNotes year={year} limits={limits} notEligible={notEligible} />
            <LimitBadges year={year} limits={limits} />
            {warnings.length > 0 && (
                <Alert>
                    <CircleAlertIcon />
                    <AlertDescription className="flex items-start justify-between gap-2">
                        <ul className="flex flex-col gap-1">
                            {warnings.map((warning) => (
                                <li key={JSON.stringify(warning)}>{text(warning)}</li>
                            ))}
                        </ul>
                        {over && (
                            <Tooltip>
                                <TooltipTrigger
                                    render={
                                        <Button
                                            variant="ghost"
                                            size="icon-sm"
                                            className="shrink-0"
                                            aria-label={p.nextSteps}
                                        />
                                    }
                                >
                                    <InfoIcon />
                                </TooltipTrigger>
                                <TooltipContent className="max-w-72">{p.nextSteps}</TooltipContent>
                            </Tooltip>
                        )}
                    </AlertDescription>
                </Alert>
            )}
            <div className="overflow-x-auto rounded-lg border">
                <Table>
                    <TableCaption>{source && p.sourceOf(source)}</TableCaption>
                    <TableHeader className="bg-muted">
                        <TableRow>
                            <TableHead scope="col">{p.month}</TableHead>
                            <TableHead scope="col" className="text-right">
                                {p.counted}
                            </TableHead>
                        </TableRow>
                    </TableHeader>
                    <TableBody>
                        {months.map((cents, index) => {
                            const month = index + 1;
                            const above = limits.grenzen !== null && cents > limits.grenzen.month;
                            return (
                                <TableRow key={month}>
                                    <TableHead scope="row" className="font-normal capitalize">
                                        {nameOf(month)}
                                    </TableHead>
                                    <TableCell className="text-right tabular-nums">
                                        <span className="inline-flex items-center gap-2">
                                            {above && (
                                                <Badge className="bg-brand-accent text-on-brand-accent">
                                                    <CircleAlertIcon aria-hidden />
                                                    {p.overMonth}
                                                </Badge>
                                            )}
                                            {cents ? money(cents) : ''}
                                        </span>
                                    </TableCell>
                                </TableRow>
                            );
                        })}
                    </TableBody>
                    <TableFooter>
                        <TableRow>
                            <TableHead scope="row">{t.common.total}</TableHead>
                            <TableCell className="text-right font-medium tabular-nums">{money(total)}</TableCell>
                        </TableRow>
                    </TableFooter>
                </Table>
            </div>
            {payments.length > 0 && (
                <div className="overflow-x-auto rounded-lg border">
                    <Table>
                        <TableCaption className="sr-only">{p.caption}</TableCaption>
                        <TableHeader className="bg-muted">
                            <TableRow>
                                <TableHead scope="col">{t.common.date}</TableHead>
                                <TableHead scope="col">{p.kind}</TableHead>
                                <TableHead scope="col" className="hidden sm:table-cell">
                                    {p.months}
                                </TableHead>
                                <TableHead scope="col" className="text-right">
                                    {t.common.amount}
                                </TableHead>
                            </TableRow>
                        </TableHeader>
                        <TableBody>
                            {payments.map((payment) => (
                                <TableRow key={payment.id}>
                                    <TableCell className="tabular-nums">{date(payment.date)}</TableCell>
                                    <TableCell className="whitespace-normal">{p.kinds[payment.kind]}</TableCell>
                                    <TableCell className="hidden sm:table-cell">
                                        {covers(payment.firstMonth, payment.lastMonth)}
                                    </TableCell>
                                    <TableCell className="text-right tabular-nums">{money(payment.cents)}</TableCell>
                                </TableRow>
                            ))}
                        </TableBody>
                    </Table>
                </div>
            )}
        </Page>
    );
}
