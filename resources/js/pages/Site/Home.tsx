// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link } from '@inertiajs/react';
import {
    ArrowRightIcon,
    BookOpenIcon,
    ChartColumnIcon,
    CheckIcon,
    CodeXmlIcon,
    EyeOffIcon,
    FingerprintIcon,
    HeartIcon,
    LayersIcon,
    LockKeyholeIcon,
    ReceiptTextIcon,
    ServerIcon,
    XIcon,
} from 'lucide-react';
import { IconTile, Ring, Section, SiteLayout, Soon, repository, type Publisher } from '@/components/site';
import { buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Item, ItemContent, ItemDescription, ItemMedia, ItemTitle } from '@/components/ui/item';
import { useMessages } from '@/lang';

/** The home page of opencash.nl; the route sends a signed-in user to the app. */
export default function Home({ publisher }: { publisher: Publisher }) {
    const t = useMessages().site;
    const features = [
        { icon: BookOpenIcon, text: t.features.items.boekhouding, soon: false },
        { icon: LayersIcon, text: t.features.items.kostenplaatsen, soon: false },
        { icon: ChartColumnIcon, text: t.features.items.rapporten, soon: false },
        { icon: ReceiptTextIcon, text: t.features.items.btw, soon: true },
    ];
    const safeguards = [
        { icon: LockKeyholeIcon, text: t.privacy.items.encryption },
        { icon: ServerIcon, text: t.privacy.items.hosting },
        { icon: EyeOffIcon, text: t.privacy.items.access },
        { icon: FingerprintIcon, text: t.privacy.items.signIn, issuer: true },
    ];
    const soon = <Soon />;

    return (
        <SiteLayout publisher={publisher}>
            <section aria-labelledby="motto" className="relative overflow-hidden">
                <Ring className="pointer-events-none absolute -top-40 -right-56 hidden size-[40rem] opacity-[0.06] lg:block" />
                <div className="relative mx-auto grid max-w-6xl items-center gap-12 px-6 py-20 lg:grid-cols-[1.15fr_1fr] lg:py-32">
                    <div className="flex flex-col items-start gap-6">
                        <h1
                            id="motto"
                            className="text-5xl font-extrabold tracking-[-0.035em] text-balance sm:text-6xl lg:text-7xl"
                        >
                            {t.motto}
                        </h1>
                        <p className="max-w-xl text-lg text-muted-foreground sm:text-xl">{t.lead}</p>
                        <div className="flex flex-wrap items-center gap-3 pt-2">
                            <Link href="/sign-in" className={buttonVariants({ size: 'lg', className: 'px-4' })}>
                                {t.signIn}
                                <ArrowRightIcon data-icon="inline-end" aria-hidden="true" />
                            </Link>
                            <p className="inline-flex h-10 items-center gap-2 rounded-md border border-dashed border-input px-4 text-sm font-medium">
                                {t.signUp}
                                {soon}
                            </p>
                        </div>
                    </div>
                    <div className="flex justify-center lg:justify-end">
                        <div className="flex size-64 items-center justify-center rounded-full bg-muted ring-1 ring-primary/15 sm:size-80 lg:size-[26rem]">
                            <Ring className="size-2/3" />
                        </div>
                    </div>
                </div>
            </section>

            <Section id="features" title={t.features.title} className="bg-secondary">
                <ul className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
                    {features.map(({ icon, text: [title, body], soon: planned }) => (
                        <li key={title} className="flex">
                            <Card className="w-full">
                                <CardHeader className="gap-4">
                                    <IconTile icon={icon} />
                                    <CardTitle className="flex flex-wrap items-center gap-2 text-lg font-bold">
                                        <h3>{title}</h3>
                                        {planned && soon}
                                    </CardTitle>
                                    <CardDescription className="text-base">{body}</CardDescription>
                                </CardHeader>
                            </Card>
                        </li>
                    ))}
                </ul>
                <Link
                    href="/functies"
                    className={buttonVariants({ variant: 'outline', size: 'lg', className: 'self-start px-4' })}
                >
                    {t.features.more}
                    <ArrowRightIcon data-icon="inline-end" aria-hidden="true" />
                </Link>
            </Section>

            <Section id="audience" title={t.audience.title}>
                <div className="grid gap-10 lg:grid-cols-2">
                    <p className="text-lg text-muted-foreground sm:text-xl">{t.audience.lead}</p>
                    <Card>
                        <CardContent className="grid gap-8 sm:grid-cols-2">
                            {[
                                {
                                    title: t.audience.yes,
                                    items: t.audience.fits,
                                    Icon: CheckIcon,
                                    tone: 'text-primary',
                                },
                                {
                                    title: t.audience.no,
                                    items: t.audience.excluded,
                                    Icon: XIcon,
                                    tone: 'text-muted-foreground',
                                },
                            ].map(({ title, items, Icon, tone }) => (
                                <div key={title} className="flex flex-col gap-3">
                                    <h3 className="font-bold">{title}</h3>
                                    <ul className="flex flex-col gap-2.5">
                                        {items.map((item) => (
                                            <li key={item} className="flex gap-2.5">
                                                <Icon className={`mt-0.5 size-5 shrink-0 ${tone}`} aria-hidden="true" />
                                                {item}
                                            </li>
                                        ))}
                                    </ul>
                                </div>
                            ))}
                        </CardContent>
                    </Card>
                </div>
            </Section>

            <Section id="privacy" title={t.privacy.title} className="bg-secondary">
                <ul className="grid gap-4 sm:grid-cols-2">
                    {safeguards.map(({ icon, text: [title, body], issuer }) => (
                        <Item key={title} variant="outline" className="items-start bg-card p-5" render={<li />}>
                            <ItemMedia>
                                <IconTile icon={icon} />
                            </ItemMedia>
                            <ItemContent className="gap-1.5">
                                <ItemTitle className="line-clamp-none text-base font-bold">
                                    <h3>{title}</h3>
                                </ItemTitle>
                                <ItemDescription className="line-clamp-none text-base">{body}</ItemDescription>
                                {issuer && (
                                    <p className="flex flex-wrap items-center gap-2 text-sm text-muted-foreground">
                                        {t.privacy.issuer}
                                        {soon}
                                    </p>
                                )}
                            </ItemContent>
                        </Item>
                    ))}
                </ul>
                <Link
                    href="/veiligheid"
                    className={buttonVariants({ variant: 'outline', size: 'lg', className: 'self-start px-4' })}
                >
                    {t.privacy.more}
                    <ArrowRightIcon data-icon="inline-end" aria-hidden="true" />
                </Link>
            </Section>

            <section aria-label={`${t.free.title}, ${t.openSource.title}`}>
                <div className="mx-auto grid max-w-6xl gap-6 px-6 py-20 md:grid-cols-2 lg:py-24">
                    <Card className="bg-brand-accent text-on-brand-accent ring-0">
                        <CardHeader className="gap-4">
                            <span className="flex size-11 items-center justify-center rounded-lg bg-on-brand-accent/10">
                                <HeartIcon className="size-5" aria-hidden="true" />
                            </span>
                            <h2 className="text-3xl font-extrabold tracking-tight">{t.free.title}</h2>
                        </CardHeader>
                        <CardContent className="gap-5 text-base">
                            <p>{t.free.body}</p>
                            <p className="flex items-center gap-2 font-semibold">
                                {t.free.donate}
                                {soon}
                            </p>
                            <Link
                                href="/over"
                                className="self-start rounded-sm font-semibold underline underline-offset-4 outline-none focus-visible:ring-3 focus-visible:ring-on-brand-accent/50"
                            >
                                {t.free.more}
                            </Link>
                        </CardContent>
                    </Card>
                    <Card>
                        <CardHeader className="gap-4">
                            <IconTile icon={CodeXmlIcon} />
                            <h2 className="text-3xl font-extrabold tracking-tight">{t.openSource.title}</h2>
                        </CardHeader>
                        <CardContent className="items-start gap-5 text-base">
                            <p>{t.openSource.body}</p>
                            <a
                                href={repository}
                                className={buttonVariants({ variant: 'outline', size: 'lg', className: 'px-4' })}
                            >
                                {t.openSource.github}
                                <ArrowRightIcon data-icon="inline-end" aria-hidden="true" />
                            </a>
                        </CardContent>
                    </Card>
                </div>
            </section>
        </SiteLayout>
    );
}
