// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { usePage } from '@inertiajs/react';
import { CircleAlertIcon, CircleCheckIcon } from 'lucide-react';

import { Alert, AlertDescription } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { useFormat, useMessages } from '@/lang';
import type { Messages } from '@/lang/nl';

export type Kind = keyof Messages['personen']['kinds'];
export type Status = 'within' | 'near' | 'overMonth' | 'overYear' | 'hourly' | 'unknown';

/** The limits and hourly norms of a calendar year with their sources, or null for what is not published. */
export interface Limits {
    grenzen: { month: number; year: number; source: string } | null;
    uurnorm: { adult: number; young: number; source: string } | null;
}

export const REGISTER = '/betalingen-aan-personen';

/** Formats the months a payment is for: one month, or the first and last. */
export function useMonths() {
    const { locale } = usePage().props;
    const month = new Intl.DateTimeFormat(locale, { month: 'short', year: 'numeric', timeZone: 'UTC' });
    return (first: string, last: string) =>
        first === last
            ? month.format(new Date(first))
            : `${month.format(new Date(first))} – ${month.format(new Date(last))}`;
}

/** Shows a status of the vrijwilligersregeling: a check within the limits, a coral badge otherwise. */
export function StatusBadge({ status }: { status: Status }) {
    const p = useMessages().personen;
    if (status === 'within') {
        return (
            <span className="flex items-center gap-1 text-sm">
                <CircleCheckIcon className="size-4 text-primary" aria-hidden />
                {p.within}
            </span>
        );
    }
    return (
        <Badge className="bg-brand-accent text-on-brand-accent">
            <CircleAlertIcon aria-hidden />
            {p[status]}
        </Badge>
    );
}

/** The limits of the year as badges, with their source. */
export function LimitBadges({ year, limits }: { year: number; limits: Limits }) {
    const p = useMessages().personen;
    const { money } = useFormat();
    return (
        <div className="flex flex-wrap items-center gap-2">
            <Badge variant="outline">
                {p.calendarYear} {year}
            </Badge>
            {limits.grenzen && (
                <>
                    <Badge variant="outline">{p.limitMonth(money(limits.grenzen.month))}</Badge>
                    <Badge variant="outline">{p.limitYear(money(limits.grenzen.year))}</Badge>
                </>
            )}
            {limits.uurnorm && (
                <Badge variant="outline">
                    {p.hourlyNorm(money(limits.uurnorm.adult), money(limits.uurnorm.young))}
                </Badge>
            )}
        </div>
    );
}

/** Says where the limits of the year come from, or that they are unknown. */
export function LimitNotes({ year, limits, notEligible }: { year: number; limits: Limits; notEligible: boolean }) {
    const p = useMessages().personen;
    return (
        <>
            {notEligible && (
                <Alert>
                    <CircleAlertIcon />
                    <AlertDescription>{p.notEligible(year)}</AlertDescription>
                </Alert>
            )}
            {!limits.grenzen && (
                <Alert>
                    <CircleAlertIcon />
                    <AlertDescription>{p.unknownYear(year)}</AlertDescription>
                </Alert>
            )}
        </>
    );
}

/** Lists the sources of the year's limits and hourly norms under a table. */
export function sources(limits: Limits): string {
    return [limits.grenzen?.source, limits.uurnorm?.source].filter(Boolean).join('; ');
}
