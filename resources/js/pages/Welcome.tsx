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
    type LucideIcon,
} from 'lucide-react';
import type { ReactNode } from 'react';

import mark from '../../../assets/brand/opencash-mark.svg';
import { LanguageSwitch } from '@/components/LanguageSwitch';
import { Badge } from '@/components/ui/badge';
import { buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Item, ItemContent, ItemDescription, ItemMedia, ItemTitle } from '@/components/ui/item';
import { useMessages } from '@/lang';

const repository = 'https://github.com/OpenHospi/OpenCash';

/** The open ring of assets/brand/README.md, drawn in the theme's tokens. */
function Ring({ className }: { className: string }) {
    return (
        <svg viewBox="0 0 48 48" aria-hidden="true" className={className}>
            <path
                d="M35.5 14.4A15 15 0 1 0 35.5 33.6"
                fill="none"
                stroke="var(--oc-primary)"
                strokeWidth="8"
                strokeLinecap="round"
            />
            <rect x="3" y="18" width="23" height="4.5" rx="2.25" fill="var(--oc-accent)" />
            <rect x="3" y="25.5" width="23" height="4.5" rx="2.25" fill="var(--oc-accent)" />
        </svg>
    );
}

function Section({
    id,
    title,
    children,
    className,
}: {
    id: string;
    title: string;
    children: ReactNode;
    className?: string;
}) {
    return (
        <section aria-labelledby={id} className={className}>
            <div className="mx-auto flex max-w-6xl flex-col gap-10 px-6 py-20 lg:py-24">
                <h2 id={id} className="text-3xl font-extrabold tracking-tight text-balance sm:text-4xl">
                    {title}
                </h2>
                {children}
            </div>
        </section>
    );
}

function IconTile({ icon: Icon }: { icon: LucideIcon }) {
    return (
        <span className="flex size-11 items-center justify-center rounded-lg bg-muted text-primary">
            <Icon className="size-5" aria-hidden="true" />
        </span>
    );
}

/** The public landing page of opencash.nl; the route sends a signed-in user to the home page. */
export default function Welcome() {
    const messages = useMessages();
    const t = messages.landing;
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
    const soon = <Badge variant="secondary">{t.soon}</Badge>;

    return (
        <div className="min-h-svh bg-background">
            <a
                href="#main"
                className="sr-only focus:not-sr-only focus:fixed focus:top-2 focus:left-2 focus:z-50 focus:rounded-md focus:bg-background focus:p-2"
            >
                {messages.layout.skip}
            </a>
            <header className="sticky top-0 z-40 border-b bg-background/85 backdrop-blur">
                <div className="mx-auto flex h-16 max-w-6xl items-center justify-between gap-3 px-6">
                    <Link
                        href="/"
                        aria-label={t.home}
                        className="flex items-center gap-2 rounded-md text-lg font-extrabold tracking-[-0.035em] outline-none focus-visible:ring-3 focus-visible:ring-ring/50"
                    >
                        <img src={mark} alt="" className="size-8" />
                        OpenCash
                    </Link>
                    <div className="flex items-center gap-2">
                        <LanguageSwitch />
                        <Link href="/sign-in" className={buttonVariants()}>
                            {t.signIn}
                        </Link>
                    </div>
                </div>
            </header>

            <main id="main" tabIndex={-1} className="outline-none">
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
                                                    <Icon
                                                        className={`mt-0.5 size-5 shrink-0 ${tone}`}
                                                        aria-hidden="true"
                                                    />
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
            </main>

            <footer className="border-t">
                <div className="mx-auto flex max-w-6xl flex-wrap items-center justify-between gap-4 px-6 py-8 text-sm text-muted-foreground">
                    <p className="flex items-center gap-2 font-extrabold tracking-[-0.035em] text-foreground">
                        <img src={mark} alt="" className="size-6" />
                        OpenCash
                    </p>
                    <p>{t.motto}</p>
                </div>
            </footer>
        </div>
    );
}
