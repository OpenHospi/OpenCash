// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router } from '@inertiajs/react';

import { type BudgetData, BudgetReport, type BudgetVersion, VersionSelect } from '@/components/budget-report';
import { BoekjaarSelect, type Boekjaren } from '@/components/boekjaar-select';
import { ExportMenu } from '@/components/export-menu';
import { Page } from '@/components/page';
import { useMessages } from '@/lang';

interface Props {
    boekjaren: Boekjaren;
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
    boekjaren,
    versions,
    version,
    shown,
    kostenplaatsen,
    onvoorzien,
    total,
    reserveringen,
}: Props) {
    const t = useMessages();
    const year = boekjaren.list.find((boekjaar) => boekjaar.id === boekjaren.shown)?.label ?? '';
    const query = `boekjaar=${boekjaren.shown}${version ? `&versie=${version}` : ''}`;
    const columns = shown.flatMap((key) => versions.filter((item) => item.key === key));

    return (
        <Page
            title={t.navigation.kostenplaatsRapport}
            crumbs={[{ label: t.navigation.rapporten }]}
            action={<ExportMenu href={`/rapporten/kostenplaatsen?${query}`} />}
            filters={
                <>
                    <BoekjaarSelect boekjaren={boekjaren} href="/rapporten/kostenplaatsen" />
                    {version && (
                        <VersionSelect
                            versions={versions}
                            value={version}
                            onChange={(versie) =>
                                router.get('/rapporten/kostenplaatsen', { boekjaar: boekjaren.shown, versie })
                            }
                        />
                    )}
                </>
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
