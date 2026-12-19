// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router } from '@inertiajs/react';

import { type BudgetData, BudgetReport, type BudgetVersion, VersionSelect } from '@/components/budget-report';
import { useBoekjaar } from '@/components/boekjaar-menu';
import { ExportMenu } from '@/components/export-menu';
import { Page } from '@/components/page';
import { useMessages } from '@/lang';

interface Props {
    /** Every version of the begroting of the boekjaar; `adoptedOn` is null while it is voorlopig. */
    versions: (BudgetVersion & { adoptedOn: string | null })[];
    /** The version picked, `vergelijken` for all side by side, or null without a begroting. */
    version: string | null;
    /** The keys of the versions whose budgets the figures hold. */
    shown: string[];
    kostenplaatsen: BudgetData['rows'];
    onvoorzien: BudgetData['onvoorzien'];
    total: BudgetData['total'];
    reserveringen: NonNullable<BudgetData['reserveringen']>;
}

/** The begroting against the realisatie per kostenplaats in the boekjaar, as the server computed them. */
export default function Kostenplaatsen({
    versions,
    version,
    shown,
    kostenplaatsen,
    onvoorzien,
    total,
    reserveringen,
}: Props) {
    const chosen = useBoekjaar();
    const t = useMessages();
    const year = chosen.label;
    const query = `boekjaar=${chosen.id}${version ? `&versie=${version}` : ''}`;
    const columns = shown.flatMap((key) => versions.filter((item) => item.key === key));

    return (
        <Page
            title={t.navigation.kostenplaatsRapport}
            crumbs={[{ label: t.navigation.rapporten }]}
            action={<ExportMenu href={`/rapporten/kostenplaatsen?${query}`} />}
            filters={
                version && (
                    <VersionSelect
                        versions={versions}
                        value={version}
                        onChange={(versie) => router.get('/rapporten/kostenplaatsen', { boekjaar: chosen.id, versie })}
                    />
                )
            }
        >
            <BudgetReport
                data={{ rows: kostenplaatsen, onvoorzien, total, reserveringen }}
                versions={columns}
                year={year}
            />
        </Page>
    );
}
