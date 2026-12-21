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

import { IconTile, PageTitle, ShotPanel, SiteLayout, Soon, type Publisher, type Screenshot } from '@/components/site';
import { useMessages } from '@/lang';
import { screenshots } from '@/lib/site-screenshots';

/** Shows what OpenCash does now, each part with a screenshot, and what is planned. */
export default function Features({ publisher, signupsOpen }: { publisher: Publisher; signupsOpen: boolean }) {
    const t = useMessages().site;
    const page = t.featuresPage;
    const groups: { key: keyof typeof page.groups; icon: LucideIcon; shot: Screenshot }[] = [
        { key: 'boeken', icon: BookOpenIcon, shot: screenshots.boeken },
        { key: 'kostenplaatsen', icon: LayersIcon, shot: screenshots.begroting },
        { key: 'declaraties', icon: ReceiptTextIcon, shot: screenshots.declaraties },
        { key: 'rapporten', icon: ChartColumnIcon, shot: screenshots.rapport },
        { key: 'rollen', icon: UsersIcon, shot: screenshots.gebruikers },
        { key: 'documenten', icon: FileTextIcon, shot: screenshots.documenten },
        { key: 'bank', icon: LandmarkIcon, shot: screenshots.teVerwerken },
        { key: 'koppelingen', icon: PlugIcon, shot: screenshots.koppelingen },
    ];
    const tones = ['tint', 'cobalt', 'tint', 'coral'] as const;

    return (
        <SiteLayout publisher={publisher} signupsOpen={signupsOpen}>
            <PageTitle title={t.pages.features} lead={page.lead} />
            <div className="mx-auto flex max-w-6xl flex-col gap-20 px-6 py-16 lg:gap-28 lg:py-24">
                {groups.map(({ key, icon, shot }, index) => {
                    const group = page.groups[key];
                    return (
                        <section
                            key={key}
                            aria-labelledby={key}
                            className="grid items-center gap-8 lg:grid-cols-2 lg:gap-16"
                        >
                            <div
                                className={`site-reveal flex flex-col items-start gap-4 ${index % 2 ? 'lg:order-last' : ''}`}
                            >
                                <IconTile icon={icon} />
                                <h2 id={key} className="scroll-mt-24 text-3xl font-extrabold tracking-tight">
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
                                    {'mcp' in group && (
                                        <li className="flex gap-2.5">
                                            <CheckIcon
                                                className="mt-0.5 size-5 shrink-0 text-primary"
                                                aria-hidden="true"
                                            />
                                            <span>
                                                {group.mcp.text}{' '}
                                                <a
                                                    href={group.mcp.manualUrl}
                                                    className="font-semibold text-primary underline underline-offset-4"
                                                >
                                                    {group.mcp.manual}
                                                </a>
                                            </span>
                                        </li>
                                    )}
                                </ul>
                            </div>
                            <ShotPanel shot={shot} alt={group.image} tone={tones[index % tones.length]} />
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
