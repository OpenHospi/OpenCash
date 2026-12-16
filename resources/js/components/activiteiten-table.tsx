// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { Link } from '@inertiajs/react';

import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useFormat, useMessages } from '@/lang';

/** One activiteit of a kostenplaats with its figures as the server computed them; no name is "Zonder activiteit". */
export interface Activiteit {
    name: string | null;
    baten: number;
    lasten: number;
    saldo: number;
    href: string;
}

/** Baten, lasten and saldo per activiteit, each opening its lines on the kostenplaats's page. */
export function ActiviteitenTable({
    kostenplaats,
    activiteiten,
}: {
    kostenplaats: string;
    activiteiten: Activiteit[];
}) {
    const t = useMessages();
    const { money } = useFormat();

    return (
        <Table>
            <TableCaption className="sr-only">{t.activiteiten.caption(kostenplaats)}</TableCaption>
            <TableHeader>
                <TableRow>
                    <TableHead>{t.activiteiten.label}</TableHead>
                    <TableHead className="text-right">{t.figures.baten}</TableHead>
                    <TableHead className="text-right">{t.figures.lasten}</TableHead>
                    <TableHead className="text-right">{t.figures.saldo}</TableHead>
                </TableRow>
            </TableHeader>
            <TableBody>
                {activiteiten.map((activiteit) => (
                    <TableRow key={activiteit.name ?? ''}>
                        <TableHead scope="row" className="font-normal">
                            <Link href={activiteit.href} className="underline-offset-4 hover:underline">
                                {activiteit.name ?? t.activiteiten.without}
                            </Link>
                        </TableHead>
                        <TableCell className="text-right tabular-nums">{money(activiteit.baten)}</TableCell>
                        <TableCell className="text-right tabular-nums">{money(activiteit.lasten)}</TableCell>
                        <TableCell className="text-right tabular-nums">{money(activiteit.saldo)}</TableCell>
                    </TableRow>
                ))}
            </TableBody>
        </Table>
    );
}
