// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { Link } from '@inertiajs/react';

import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useFormat, useMessages } from '@/lang';

/** One subkostenplaats of a kostenplaats with its figures as the server computed them; no name is "Zonder subkostenplaats". */
export interface Subkostenplaats {
    number: string | null;
    name: string | null;
    baten: number;
    lasten: number;
    saldo: number;
    href: string;
}

/** Baten, lasten and saldo per subkostenplaats, each opening its lines on the kostenplaats's page. */
export function SubkostenplaatsenTable({
    kostenplaats,
    subkostenplaatsen,
}: {
    kostenplaats: string;
    subkostenplaatsen: Subkostenplaats[];
}) {
    const t = useMessages();
    const { money } = useFormat();

    return (
        <Table>
            <TableCaption className="sr-only">{t.subkostenplaatsen.caption(kostenplaats)}</TableCaption>
            <TableHeader>
                <TableRow>
                    <TableHead>{t.subkostenplaatsen.label}</TableHead>
                    <TableHead className="text-right">{t.figures.baten}</TableHead>
                    <TableHead className="text-right">{t.figures.lasten}</TableHead>
                    <TableHead className="text-right">{t.figures.saldo}</TableHead>
                </TableRow>
            </TableHeader>
            <TableBody>
                {subkostenplaatsen.map((subkostenplaats) => (
                    <TableRow key={subkostenplaats.name ?? ''}>
                        <TableHead scope="row" className="font-normal">
                            <Link href={subkostenplaats.href} className="underline-offset-4 hover:underline">
                                {subkostenplaats.number && (
                                    <span className="text-muted-foreground tabular-nums">
                                        {subkostenplaats.number}{' '}
                                    </span>
                                )}
                                {subkostenplaats.name ?? t.subkostenplaatsen.without}
                            </Link>
                        </TableHead>
                        <TableCell className="text-right tabular-nums">{money(subkostenplaats.baten)}</TableCell>
                        <TableCell className="text-right tabular-nums">{money(subkostenplaats.lasten)}</TableCell>
                        <TableCell className="text-right tabular-nums">{money(subkostenplaats.saldo)}</TableCell>
                    </TableRow>
                ))}
            </TableBody>
        </Table>
    );
}
