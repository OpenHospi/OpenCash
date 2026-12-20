// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { ArrowRightIcon, CodeXmlIcon, HeartIcon, LandmarkIcon, ScaleIcon } from 'lucide-react';

import { IconTile, PageTitle, SiteLayout, Soon, repository, type Publisher } from '@/components/site';
import { Card, CardContent, CardHeader } from '@/components/ui/card';
import { useMessages } from '@/lang';

const outbound = 'inline-flex items-center gap-1.5 self-start font-semibold text-primary underline underline-offset-4';

/** Tells who makes OpenCash, how it is paid for and how decisions are made. */
export default function About({ publisher, signupsOpen }: { publisher: Publisher; signupsOpen: boolean }) {
    const t = useMessages().site;
    const page = t.aboutPage;
    const blocks = [
        { id: 'stichting', icon: LandmarkIcon, text: page.stichting, extra: null },
        {
            id: 'free',
            icon: HeartIcon,
            text: page.free,
            extra: (
                <p className="flex flex-wrap items-center gap-2 font-semibold">
                    {page.donate}
                    <Soon />
                </p>
            ),
        },
        {
            id: 'open-source',
            icon: CodeXmlIcon,
            text: page.openSource,
            extra: (
                <a href={repository} className={outbound}>
                    {t.openSource.github}
                    <ArrowRightIcon className="size-4" aria-hidden="true" />
                </a>
            ),
        },
        {
            id: 'governance',
            icon: ScaleIcon,
            text: page.governance,
            extra: (
                <a href={`${repository}/blob/main/GOVERNANCE.md`} className={outbound}>
                    {page.governanceLink}
                    <ArrowRightIcon className="size-4" aria-hidden="true" />
                </a>
            ),
        },
    ];

    return (
        <SiteLayout publisher={publisher} signupsOpen={signupsOpen}>
            <PageTitle title={t.pages.about} lead={t.motto} />
            <div className="mx-auto grid max-w-6xl gap-6 px-6 py-16 md:grid-cols-2 lg:py-24">
                {blocks.map(({ id, icon, text: [title, body], extra }) => (
                    <section key={id} aria-labelledby={id} className="flex">
                        <Card className="w-full">
                            <CardHeader className="gap-4">
                                <IconTile icon={icon} />
                                <h2 id={id} className="text-2xl font-extrabold tracking-tight">
                                    {title}
                                </h2>
                            </CardHeader>
                            <CardContent className="flex flex-col gap-4 text-base">
                                <p>{body}</p>
                                {extra}
                            </CardContent>
                        </Card>
                    </section>
                ))}
            </div>
        </SiteLayout>
    );
}
