// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router, usePage } from '@inertiajs/react';
import { CalendarIcon, ChevronDownIcon } from 'lucide-react';

import type { Shell } from '@/components/app-sidebar';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuRadioGroup,
    DropdownMenuRadioItem,
    DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { useMessages } from '@/lang';

/** One boekjaar of the vereniging as the top bar lists it. */
export interface BoekjaarItem {
    id: number;
    label: string;
    closed: boolean;
}

/** The boekjaren, the one every page shows for the session, and the one today falls in. */
export interface BoekjaarChoice {
    list: BoekjaarItem[];
    shown: number;
    current: number | null;
}

// The filters that mean the same in every boekjaar; a month, a page or a version does not.
const KEPT = ['rekeningen', 'kostenplaats', 'verberg', 'zoek', 'status'];

/** Opens the page again in boekjaar `id`, which the server keeps as the session's choice. */
function choose(id: number) {
    const query = new URLSearchParams(window.location.search);
    const kept = Object.fromEntries([...query].filter(([key]) => KEPT.includes(key)));
    router.get(window.location.pathname, { ...kept, boekjaar: String(id) });
}

/**
 * Returns the boekjaar the pages show. Only a page behind the books or every declaratie calls it,
 * and the server names a boekjaar for exactly those users.
 */
export function useBoekjaar(): BoekjaarItem {
    const choice = usePage<{ shell: Shell }>().props.shell.boekjaar;
    const shown = choice?.list.find((boekjaar) => boekjaar.id === choice.shown);
    if (!shown) {
        throw new Error('The shell names no boekjaar for this page.');
    }
    return shown;
}

/** Picks the boekjaar for the whole app, at the right of the top bar. */
export function BoekjaarMenu({ choice }: { choice: BoekjaarChoice }) {
    const t = useMessages();
    const shown = choice.list.find((boekjaar) => boekjaar.id === choice.shown);
    if (!shown) {
        return null;
    }

    return (
        <DropdownMenu>
            <DropdownMenuTrigger
                render={
                    <Button
                        variant="ghost"
                        size="sm"
                        className="shrink-0"
                        aria-label={`${t.common.boekjaar} ${shown.label}`}
                    />
                }
            >
                <CalendarIcon aria-hidden="true" className="max-sm:hidden" />
                {shown.label}
                <ChevronDownIcon aria-hidden="true" />
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end" className="w-auto">
                <DropdownMenuRadioGroup value={String(choice.shown)} onValueChange={(id: string) => choose(Number(id))}>
                    {choice.list.map((boekjaar) => (
                        <DropdownMenuRadioItem key={boekjaar.id} value={String(boekjaar.id)} closeOnClick>
                            {boekjaar.label}
                            {boekjaar.closed && <span className="text-muted-foreground">{t.boekjaarMenu.closed}</span>}
                        </DropdownMenuRadioItem>
                    ))}
                </DropdownMenuRadioGroup>
            </DropdownMenuContent>
        </DropdownMenu>
    );
}

/** Says on every page that another boekjaar than the current one shows, with the way back. */
export function BoekjaarNotice({ choice }: { choice: BoekjaarChoice }) {
    const t = useMessages();
    const shown = choice.list.find((boekjaar) => boekjaar.id === choice.shown);
    if (!shown || choice.current === null || choice.shown === choice.current) {
        return null;
    }
    const current = choice.current;

    return (
        <Alert>
            <CalendarIcon />
            <AlertDescription className="flex flex-wrap items-center justify-between gap-2">
                <span>
                    {shown.closed ? t.boekjaarMenu.viewingClosed(shown.label) : t.boekjaarMenu.viewing(shown.label)}
                </span>
                <Button size="sm" variant="outline" onClick={() => choose(current)}>
                    {t.boekjaarMenu.toCurrent}
                </Button>
            </AlertDescription>
        </Alert>
    );
}
