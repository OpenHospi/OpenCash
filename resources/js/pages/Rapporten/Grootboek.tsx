// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { AccountLink, type AccountKind } from '@/components/account-link';
import { ExportMenu } from '@/components/export-menu';
import { BoekjaarSelect, type Boekjaren } from '@/components/boekjaar-select';
import { Page } from '@/components/page';
import { Card, CardContent } from '@/components/ui/card';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useFormat, useMessages } from '@/lang';

/** An account with its eindsaldo on its own side, as the server computed it. */
export interface AccountLine {
    id: number;
    number: string;
    name: string;
    cents: number;
}

interface Props {
    boekjaren: Boekjaren;
    groups: { kind: AccountKind; lines: AccountLine[] }[];
}

/** Lists the accounts with lines by kind; each opens its own page in the boekjaar. */
export default function Grootboek({ boekjaren, groups }: Props) {
    const t = useMessages();
    const { money } = useFormat();
    const year = boekjaren.list.find((boekjaar) => boekjaar.id === boekjaren.shown)?.label ?? '';

    return (
        <Page
            title={t.navigation.grootboek}
            crumbs={[{ label: t.navigation.rapporten }]}
            action={<ExportMenu href={`/rapporten/grootboek?boekjaar=${boekjaren.shown}`} />}
            filters={<BoekjaarSelect boekjaren={boekjaren} href="/rapporten/grootboek" />}
        >
            {groups.length === 0 && <p className="text-muted-foreground">{t.rapporten.empty}</p>}
            {groups.map((group) => (
                <Card key={group.kind}>
                    <CardContent>
                        <Table>
                            <TableCaption className="sr-only">
                                {t.rapporten.caption(t.kinds[group.kind], year)}
                            </TableCaption>
                            <TableHeader>
                                <TableRow>
                                    <TableHead>{t.kinds[group.kind]}</TableHead>
                                    <TableHead className="text-right">{t.rekening.end}</TableHead>
                                </TableRow>
                            </TableHeader>
                            <TableBody>
                                {group.lines.map((line) => (
                                    <TableRow key={line.id}>
                                        <TableHead
                                            scope="row"
                                            className="font-normal whitespace-normal hyphens-auto max-sm:wrap-anywhere"
                                        >
                                            <AccountLink
                                                number={line.number}
                                                name={line.name}
                                                href={`/rapporten/grootboek/${line.id}?boekjaar=${boekjaren.shown}`}
                                            />
                                        </TableHead>
                                        <TableCell className="text-right tabular-nums">{money(line.cents)}</TableCell>
                                    </TableRow>
                                ))}
                            </TableBody>
                        </Table>
                    </CardContent>
                </Card>
            ))}
        </Page>
    );
}
