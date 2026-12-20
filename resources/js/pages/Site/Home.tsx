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
    FileTextIcon,
    FingerprintIcon,
    HeartIcon,
    LandmarkIcon,
    LayersIcon,
    LockKeyholeIcon,
    PlugIcon,
    ReceiptTextIcon,
    ServerIcon,
    UsersIcon,
    XIcon,
} from 'lucide-react';
import {
    IconTile,
    Ring,
    Section,
    Shot,
    ShotPanel,
    SiteLayout,
    SignUp,
    Soon,
    repository,
    type Publisher,
} from '@/components/site';
import { HostLink, useHosts } from '@/components/host-link';
import { buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardHeader } from '@/components/ui/card';
import { useMessages } from '@/lang';
import { screenshots } from '@/lib/site-screenshots';

/** The home page of opencash.nl; the route sends a signed-in user to the app. */
export default function Home({ publisher, signupsOpen }: { publisher: Publisher; signupsOpen: boolean }) {
    const t = useMessages().site;
    const hosts = useHosts();
    const groups = t.featuresPage.groups;
    const features = [
        { icon: BookOpenIcon, text: t.features.items.boekhouding, shot: screenshots.boeken, alt: groups.boeken.image },
        {
            icon: LayersIcon,
            text: t.features.items.kostenplaatsen,
            shot: screenshots.begroting,
            alt: groups.kostenplaatsen.image,
        },
        {
            icon: ReceiptTextIcon,
            text: t.features.items.declaraties,
            shot: screenshots.declaraties,
            alt: groups.declaraties.image,
        },
        {
            icon: ChartColumnIcon,
            text: t.features.items.rapporten,
            shot: screenshots.rapport,
            alt: groups.rapporten.image,
        },
    ] as const;
    const tones = ['tint', 'cobalt', 'coral', 'tint'] as const;
    const more = [
        { key: 'bank', icon: LandmarkIcon },
        { key: 'koppelingen', icon: PlugIcon },
        { key: 'documenten', icon: FileTextIcon },
        { key: 'rollen', icon: UsersIcon },
    ] as const;
    const safeguards = [
        { icon: LockKeyholeIcon, text: t.privacy.items.encryption },
        { icon: ServerIcon, text: t.privacy.items.hosting },
        { icon: EyeOffIcon, text: t.privacy.items.access },
        { icon: FingerprintIcon, text: t.privacy.items.signIn },
    ];

    return (
        <SiteLayout publisher={publisher} signupsOpen={signupsOpen}>
            <section
                aria-labelledby="motto"
                className="relative overflow-hidden bg-linear-to-b from-muted to-background"
            >
                <div className="relative mx-auto grid max-w-6xl items-center gap-14 px-6 pt-16 pb-20 lg:grid-cols-[1fr_1.15fr] lg:pt-24 lg:pb-24">
                    <div className="site-rise flex flex-col items-start gap-6">
                        <h1
                            id="motto"
                            className="text-5xl font-extrabold tracking-[-0.035em] text-balance sm:text-6xl lg:text-7xl"
                        >
                            {t.motto}
                        </h1>
                        <p className="max-w-xl text-lg text-muted-foreground sm:text-xl">{t.lead}</p>
                        <div className="flex flex-wrap items-center gap-3 pt-2">
                            {signupsOpen && <SignUp open />}
                            <HostLink
                                href={`${hosts.app}/sign-in`}
                                className={buttonVariants({
                                    variant: signupsOpen ? 'outline' : 'default',
                                    size: 'lg',
                                    className: 'px-4',
                                })}
                            >
                                {t.signIn}
                                {!signupsOpen && <ArrowRightIcon data-icon="inline-end" aria-hidden="true" />}
                            </HostLink>
                            <Link
                                href="/functies"
                                className={buttonVariants({ variant: 'outline', size: 'lg', className: 'px-4' })}
                            >
                                {t.features.more}
                            </Link>
                        </div>
                        {!signupsOpen && <SignUp open={false} className="self-start" />}
                        <ul className="flex flex-wrap gap-x-6 gap-y-2 pt-2 text-sm font-semibold">
                            {[t.free.title, t.openSource.title, t.privacy.items.hosting[0]].map((fact) => (
                                <li key={fact} className="flex items-center gap-2">
                                    <CheckIcon className="size-4 text-primary" aria-hidden="true" />
                                    {fact}
                                </li>
                            ))}
                        </ul>
                    </div>
                    <div className="site-rise relative [--site-delay:0.15s] lg:-mr-48">
                        <Ring className="site-draw pointer-events-none absolute -top-16 -left-10 size-56 sm:-top-24 sm:-left-20 sm:size-72 lg:-top-28 lg:-left-36 lg:size-96" />
                        <Shot shot={screenshots.overzicht} alt={t.shots.overzicht} eager className="relative" />
                        <Shot
                            shot={screenshots.declaratiesTelefoon}
                            alt={t.shots.telefoon}
                            phone
                            className="absolute -bottom-16 -left-6 hidden w-36 rounded-2xl sm:block lg:-left-12 lg:w-40"
                        />
                    </div>
                </div>
            </section>

            <Section id="features" title={t.features.title}>
                <div className="flex flex-col gap-16 lg:gap-20">
                    {features.map(({ icon, text: [title, body], shot, alt }, index) => (
                        <div key={title} className="grid items-center gap-8 lg:grid-cols-2 lg:gap-16">
                            <div
                                className={`site-reveal flex flex-col items-start gap-4 ${index % 2 ? 'lg:order-last' : ''}`}
                            >
                                <IconTile icon={icon} />
                                <h3 className="text-2xl font-extrabold tracking-tight sm:text-3xl">{title}</h3>
                                <p className="max-w-md text-lg text-muted-foreground">{body}</p>
                            </div>
                            <ShotPanel shot={shot} alt={alt} tone={tones[index]} />
                        </div>
                    ))}
                </div>
                <div className="site-reveal flex flex-col gap-5">
                    <h3 className="text-xl font-bold">{t.features.also}</h3>
                    <ul className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
                        {more.map(({ key, icon: Icon }) => (
                            <li key={key} className="flex">
                                <Link
                                    href={`/functies#${key}`}
                                    className="group flex w-full items-center gap-3 rounded-xl border bg-card p-4 font-semibold outline-none transition hover:-translate-y-0.5 hover:border-primary/40 hover:shadow-md focus-visible:ring-3 focus-visible:ring-ring/50 motion-reduce:transition-none motion-reduce:hover:translate-y-0"
                                >
                                    <IconTile icon={Icon} />
                                    <span className="flex-1">{groups[key].title}</span>
                                    <ArrowRightIcon
                                        className="size-4 text-muted-foreground transition group-hover:translate-x-0.5 group-hover:text-primary motion-reduce:transition-none"
                                        aria-hidden="true"
                                    />
                                </Link>
                            </li>
                        ))}
                    </ul>
                </div>
                <Link
                    href="/functies"
                    className={buttonVariants({ variant: 'outline', size: 'lg', className: 'self-start px-4' })}
                >
                    {t.features.more}
                    <ArrowRightIcon data-icon="inline-end" aria-hidden="true" />
                </Link>
            </Section>

            <Section id="audience" title={t.audience.title} className="bg-secondary">
                <div className="grid gap-10 lg:grid-cols-2">
                    <p className="text-lg text-muted-foreground sm:text-xl">{t.audience.lead}</p>
                    <Card className="site-reveal">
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

            <section aria-labelledby="privacy" className="relative overflow-hidden bg-primary text-primary-foreground">
                <Ring
                    stroke="currentColor"
                    bars={false}
                    className="pointer-events-none absolute -right-40 -bottom-56 size-[36rem] opacity-10"
                />
                <div className="relative mx-auto flex max-w-6xl flex-col gap-10 px-6 py-20 lg:py-24">
                    <h2 id="privacy" className="text-3xl font-extrabold tracking-tight text-balance sm:text-4xl">
                        {t.privacy.title}
                    </h2>
                    <ul className="grid gap-8 sm:grid-cols-2 lg:grid-cols-4">
                        {safeguards.map(({ icon: Icon, text: [title, body] }) => (
                            <li key={title} className="site-reveal flex flex-col gap-3">
                                <span className="flex size-11 items-center justify-center rounded-lg bg-primary-foreground/10">
                                    <Icon className="size-5" aria-hidden="true" />
                                </span>
                                <h3 className="text-lg font-bold">{title}</h3>
                                <p className="text-primary-foreground/85">{body}</p>
                            </li>
                        ))}
                    </ul>
                    <Link
                        href="/veiligheid"
                        className={buttonVariants({ variant: 'secondary', size: 'lg', className: 'self-start px-4' })}
                    >
                        {t.privacy.more}
                        <ArrowRightIcon data-icon="inline-end" aria-hidden="true" />
                    </Link>
                </div>
            </section>

            <section aria-label={`${t.free.title}, ${t.openSource.title}`}>
                <div className="mx-auto grid max-w-6xl gap-6 px-6 py-20 md:grid-cols-2 lg:py-24">
                    <Card className="site-reveal relative overflow-hidden bg-brand-accent text-on-brand-accent ring-0">
                        <Ring
                            stroke="currentColor"
                            bars={false}
                            className="pointer-events-none absolute -right-16 -bottom-20 size-64 opacity-10"
                        />
                        <CardHeader className="relative gap-4">
                            <span className="flex size-11 items-center justify-center rounded-lg bg-on-brand-accent/10">
                                <HeartIcon className="size-5" aria-hidden="true" />
                            </span>
                            <h2 className="text-3xl font-extrabold tracking-tight">{t.free.title}</h2>
                        </CardHeader>
                        <CardContent className="relative gap-5 text-base">
                            <p>{t.free.body}</p>
                            <p className="flex items-center gap-2 font-semibold">
                                {t.free.donate}
                                <Soon />
                            </p>
                            <Link
                                href="/over"
                                className="self-start rounded-sm font-semibold underline underline-offset-4 outline-none focus-visible:ring-3 focus-visible:ring-on-brand-accent/50"
                            >
                                {t.free.more}
                            </Link>
                        </CardContent>
                    </Card>
                    <Card className="site-reveal">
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
