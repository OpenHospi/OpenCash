// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { type CatalogueEntry, IntegrationCard, KOPPELINGEN } from '@/components/integration';
import { SettingsLayout } from '@/components/settings-layout';
import { useMessages } from '@/lang';
import { useVerenigingSections } from '@/lib/settings-sections';

interface Props {
    integrations: CatalogueEntry[];
}

const KINDS: CatalogueEntry['kind'][] = ['betalingen', 'bank', 'leden', 'facturen', 'assistenten'];

// The catalogue of Koppelingen: a card per integration, in the order of their kind (docs/ARCHITECTURE.md 5).
// Each card opens the integration's page, where the penningmeester connects it.
export default function Koppelingen({ integrations }: Props) {
    const t = useMessages();
    const sections = useVerenigingSections();

    return (
        <SettingsLayout title={t.settings.vereniging.title} sections={sections} current={KOPPELINGEN}>
            <div className="grid gap-4 md:grid-cols-2">
                {KINDS.flatMap((kind) => integrations.filter((integration) => integration.kind === kind)).map(
                    (integration) => (
                        <IntegrationCard key={integration.slug} integration={integration} />
                    ),
                )}
            </div>
        </SettingsLayout>
    );
}
