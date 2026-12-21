// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { useBoekjaar } from '@/components/boekjaar-menu';
import { ExportMenu } from '@/components/export-menu';
import { Page } from '@/components/page';
import { Badge } from '@/components/ui/badge';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { useFormat, useMessages } from '@/lang';

interface Props {
    state: 'open' | 'afgesloten' | 'vastgesteld';
    vastgesteldOn: string | null;
    /** The begroting version the overview compares with: the adopted one, else the latest. */
    begroting: { name: string; adoptedOn: string | null } | null;
    /** The begroting of the next boekjaar, when one was entered. */
    next: { label: string; name: string } | null;
}

/** What the ALV-overzicht of the boekjaar holds; the server builds it as a PDF or a workbook from the reports. */
export default function AlvOverzicht({ state, vastgesteldOn, begroting, next }: Props) {
    const chosen = useBoekjaar();
    const t = useMessages();
    const a = t.rapporten.alv;
    const { date } = useFormat();
    const begrotingLine = begroting
        ? `${begroting.name}, ${begroting.adoptedOn ? a.adoptedOn(date(begroting.adoptedOn)) : a.voorlopig}`
        : a.noBegroting;
    const sections = [
        a.sections.voorblad,
        a.sections.balans,
        a.sections.resultaat,
        `${a.sections.kostenplaatsen} (${begrotingLine})`,
        ...(next ? [`${a.sections.next(next.label)} (${next.name})`] : []),
        a.sections.toelichting,
        a.sections.ondertekening,
    ];

    return (
        <Page
            title={t.navigation.alvOverzicht}
            crumbs={[{ label: t.navigation.rapporten }]}
            action={<ExportMenu href={`/rapporten/alv-overzicht?boekjaar=${chosen.id}`} formats={['pdf', 'xlsx']} />}
        >
            <Card className="max-w-2xl">
                <CardHeader>
                    <CardTitle className="flex flex-wrap items-center gap-2">
                        <h2>{`${t.navigation.alvOverzicht} ${chosen.label}`}</h2>
                        <Badge variant={state === 'open' ? 'outline' : 'secondary'}>
                            {state === 'vastgesteld' && vastgesteldOn
                                ? a.adoptedOn(date(vastgesteldOn))
                                : a.states[state]}
                        </Badge>
                    </CardTitle>
                </CardHeader>
                <CardContent>
                    <ol className="flex list-decimal flex-col gap-1 pl-5 text-sm">
                        {sections.map((section) => (
                            <li key={section}>{section}</li>
                        ))}
                    </ol>
                </CardContent>
            </Card>
        </Page>
    );
}
