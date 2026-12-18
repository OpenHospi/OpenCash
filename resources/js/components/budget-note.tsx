// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { CircleAlertIcon, TriangleAlertIcon } from 'lucide-react';

import { type Numbered } from '@/components/numbered-select';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { useMessages } from '@/lang';

/**
 * Per kostenplaats id with begrote lasten: the lasten a booking may still add before it reaches the
 * warning threshold (`near`, null once past it) and before it goes over budget (`over`).
 */
export type Budgets = Record<string, { near: number | null; over: number }>;

/**
 * Notes, without blocking, each kostenplaats this booking takes past the warning threshold or over
 * budget. The server computed how much room each kostenplaats has; the form only adds its own lines
 * per kostenplaats to compare.
 */
// NOTE: owner's answer on #391 (docs/ARCHITECTURE.md 4.5): a budget never blocks a booking.
export function BudgetNote({
    budgets,
    kostenplaatsen,
    added,
}: {
    budgets: Budgets;
    kostenplaatsen: Numbered[];
    added: { kostenplaats: string; cents: number }[];
}) {
    const n = useMessages().newBooking;
    const sums = new Map<string, number>();
    for (const line of added) {
        sums.set(line.kostenplaats, (sums.get(line.kostenplaats) ?? 0) + line.cents);
    }
    const notes = kostenplaatsen.flatMap((kostenplaats): { warning: 'near' | 'over'; text: string }[] => {
        const room = budgets[kostenplaats.value];
        const cents = sums.get(kostenplaats.value) ?? 0;
        if (!room || cents <= 0) return [];
        const label = `${kostenplaats.number} ${kostenplaats.name}`;
        if (cents > room.over) return [{ warning: 'over', text: n.budgetOver(label) }];
        if (room.near !== null && cents >= room.near) return [{ warning: 'near', text: n.budgetNear(label) }];
        return [];
    });

    return (
        <div aria-live="polite">
            {notes.length > 0 && (
                <Alert>
                    {notes.some((note) => note.warning === 'over') ? <CircleAlertIcon /> : <TriangleAlertIcon />}
                    <AlertTitle>{n.budgetNote}</AlertTitle>
                    <AlertDescription>
                        {notes.map((note) => (
                            <p key={note.text}>{note.text}</p>
                        ))}
                    </AlertDescription>
                </Alert>
            )}
        </div>
    );
}
