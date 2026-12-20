// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import {
    BookOpenIcon,
    ChartColumnIcon,
    CheckIcon,
    ClockIcon,
    FileTextIcon,
    LandmarkIcon,
    LayersIcon,
    PlugIcon,
    ReceiptTextIcon,
    UsersIcon,
    type LucideIcon,
} from 'lucide-react';

// The screenshots of the manual (docs.opencash.nl), taken by the browser journeys of the synthetic
// proefvereniging in light mode.
import begroting from '../../../../docs-site/public/screenshots/begroting.png';
import begrotingRapport from '../../../../docs-site/public/screenshots/begroting-rapport.png';
import declaratie from '../../../../docs-site/public/screenshots/declaratie-beoordelen.png';
import documenten from '../../../../docs-site/public/screenshots/documenten.png';
import gebruikers from '../../../../docs-site/public/screenshots/gebruikers-en-rollen-uitgenodigd.png';
import koppelingen from '../../../../docs-site/public/screenshots/koppelingen.png';
import nieuweBoeking from '../../../../docs-site/public/screenshots/nieuwe-boeking-btw.png';
import teVerwerken from '../../../../docs-site/public/screenshots/te-verwerken.png';
import { IconTile, PageTitle, SiteLayout, Soon, type Publisher } from '@/components/site';
import { useMessages } from '@/lang';

/** Shows what OpenCash does now, each part with a screenshot, and what is planned. */
export default function Features({ publisher }: { publisher: Publisher }) {
    const t = useMessages().site;
    const page = t.featuresPage;
    const groups: { key: keyof typeof page.groups; icon: LucideIcon; image: string; width: number; height: number }[] =
        [
            { key: 'boeken', icon: BookOpenIcon, image: nieuweBoeking, width: 1440, height: 1044 },
            { key: 'kostenplaatsen', icon: LayersIcon, image: begroting, width: 1440, height: 900 },
            { key: 'declaraties', icon: ReceiptTextIcon, image: declaratie, width: 1440, height: 900 },
            { key: 'rapporten', icon: ChartColumnIcon, image: begrotingRapport, width: 1440, height: 900 },
            { key: 'rollen', icon: UsersIcon, image: gebruikers, width: 1440, height: 900 },
            { key: 'documenten', icon: FileTextIcon, image: documenten, width: 1440, height: 900 },
            { key: 'bank', icon: LandmarkIcon, image: teVerwerken, width: 1280, height: 720 },
            { key: 'koppelingen', icon: PlugIcon, image: koppelingen, width: 1280, height: 725 },
        ];

    return (
        <SiteLayout publisher={publisher}>
            <PageTitle title={t.pages.features} lead={page.lead} />
            <div className="mx-auto flex max-w-6xl flex-col gap-20 px-6 py-16 lg:gap-28 lg:py-24">
                {groups.map(({ key, icon, image, width, height }) => {
                    const group = page.groups[key];
                    return (
                        <section
                            key={key}
                            aria-labelledby={key}
                            className="grid items-center gap-8 lg:grid-cols-[2fr_3fr] lg:gap-14"
                        >
                            <div className="flex flex-col items-start gap-4">
                                <IconTile icon={icon} />
                                <h2
                                    id={key}
                                    className="flex flex-wrap items-center gap-3 text-3xl font-extrabold tracking-tight"
                                >
                                    {group.title}
                                </h2>
                                <p className="text-lg text-muted-foreground">{group.body}</p>
                                <ul className="flex flex-col gap-2.5">
                                    {group.points.map((point) => (
                                        <li key={point} className="flex gap-2.5">
                                            <CheckIcon
                                                className="mt-0.5 size-5 shrink-0 text-primary"
                                                aria-hidden="true"
                                            />
                                            {point}
                                        </li>
                                    ))}
                                </ul>
                            </div>
                            <img
                                src={image}
                                alt={group.image}
                                width={width}
                                height={height}
                                loading="lazy"
                                className="h-auto w-full rounded-xl border shadow-sm"
                            />
                        </section>
                    );
                })}

                <section aria-labelledby="planned" className="flex flex-col gap-8">
                    <h2 id="planned" className="text-3xl font-extrabold tracking-tight">
                        {page.planned.title}
                    </h2>
                    <ul className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
                        {page.planned.items.map((item) => (
                            <li key={item} className="flex items-start gap-3 rounded-lg border bg-card p-4">
                                <ClockIcon
                                    className="mt-0.5 size-5 shrink-0 text-muted-foreground"
                                    aria-hidden="true"
                                />
                                <span className="flex flex-1 flex-wrap items-center gap-2">
                                    {item}
                                    <Soon />
                                </span>
                            </li>
                        ))}
                    </ul>
                </section>
            </div>
        </SiteLayout>
    );
}
