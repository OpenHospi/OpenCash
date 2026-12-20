// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { type CatalogueEntry, IntegrationCard, KOPPELINGEN } from '@/components/integration';
import { SettingsLayout } from '@/components/settings-layout';
import { useMessages } from '@/lang';
import { useVerenigingSections } from '@/lib/settings-sections';

interface Props {
    integrations: CatalogueEntry[];
    canEdit: boolean;
}

const KINDS: CatalogueEntry['kind'][] = ['betalingen', 'bank', 'leden', 'facturen', 'assistenten'];

// The catalogue of Koppelingen: a card per integration, grouped by kind (docs/ARCHITECTURE.md 5).
// Only the penningmeester of an approved vereniging connects.
export default function Koppelingen({ integrations, canEdit }: Props) {
    const t = useMessages();
    const k = t.koppelingen;
    const sections = useVerenigingSections();

    return (
        <SettingsLayout title={t.settings.vereniging.title} sections={sections} current={KOPPELINGEN}>
            {KINDS.map((kind) => {
                const cards = integrations.filter((integration) => integration.kind === kind);
                return (
                    cards.length > 0 && (
                        <section key={kind} aria-labelledby={`kind-${kind}`} className="flex flex-col gap-3">
                            <h3 id={`kind-${kind}`} className="text-sm font-medium text-muted-foreground">
                                {k.kinds[kind]}
                            </h3>
                            <div className="grid gap-3 sm:grid-cols-2">
                                {cards.map((integration) => (
                                    <IntegrationCard
                                        key={integration.slug}
                                        integration={integration}
                                        canEdit={canEdit}
                                    />
                                ))}
                            </div>
                        </section>
                    )
                );
            })}
        </SettingsLayout>
    );
}
