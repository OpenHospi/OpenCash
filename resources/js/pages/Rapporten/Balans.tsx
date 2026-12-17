// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { TriangleAlertIcon } from 'lucide-react';

import { ExportMenu } from '@/components/export-menu';
import { BoekjaarSelect, type Boekjaren } from '@/components/boekjaar-select';
import { Page } from '@/components/page';
import { type ReportGroup, ReportGroups } from '@/components/report-groups';
import { Alert, AlertTitle } from '@/components/ui/alert';
import { useFormat, useMessages } from '@/lang';

interface Props {
    boekjaren: Boekjaren;
    activa: ReportGroup[];
    passiva: ReportGroup[];
    totals: { activa: number; passiva: number };
    /** The floor of the algemene reserve the penningmeester set, and whether the reserve is below it. */
    floor: { cents: number; reserve: number; below: boolean } | null;
}

/** The activa and the passiva at the end of the boekjaar per RGS category, as the server computed them. */
export default function Balans({ boekjaren, activa, passiva, totals, floor }: Props) {
    const t = useMessages();
    const { money } = useFormat();
    const year = boekjaren.list.find((boekjaar) => boekjaar.id === boekjaren.shown)?.label ?? '';

    return (
        <Page
            title={t.navigation.balans}
            crumbs={[{ label: t.navigation.rapporten }]}
            action={<ExportMenu href={`/rapporten/balans?boekjaar=${boekjaren.shown}`} />}
            filters={<BoekjaarSelect boekjaren={boekjaren} href="/rapporten/balans" />}
        >
            {floor?.below && (
                <Alert>
                    <TriangleAlertIcon />
                    <AlertTitle>{t.rapporten.belowFloor(money(floor.reserve), money(floor.cents))}</AlertTitle>
                </Alert>
            )}
            <div className="grid gap-6 xl:grid-cols-2">
                <ReportGroups
                    title={t.rapporten.activa}
                    year={year}
                    boekjaar={boekjaren.shown}
                    groups={activa}
                    total={totals.activa}
                />
                <ReportGroups
                    title={t.rapporten.passiva}
                    year={year}
                    boekjaar={boekjaren.shown}
                    groups={passiva}
                    total={totals.passiva}
                />
            </div>
        </Page>
    );
}
