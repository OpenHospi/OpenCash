// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link } from '@inertiajs/react';
import {
    ArrowRightIcon,
    CodeXmlIcon,
    EyeOffIcon,
    FingerprintIcon,
    LockKeyholeIcon,
    ServerIcon,
    type LucideIcon,
} from 'lucide-react';

import { IconTile, PageTitle, SiteLayout, Soon, repository, type Publisher } from '@/components/site';
import { buttonVariants } from '@/components/ui/button';
import { Item, ItemContent, ItemDescription, ItemMedia, ItemTitle } from '@/components/ui/item';
import { useMessages } from '@/lang';

/** Shows how OpenCash keeps a vereniging's bookkeeping its own, with the texts behind it. */
export default function Security({ publisher }: { publisher: Publisher }) {
    const t = useMessages().site;
    const items = t.securityPage.items;
    const safeguards: { icon: LucideIcon; text: string[]; issuer?: boolean; code?: boolean }[] = [
        { icon: LockKeyholeIcon, text: items.encryption },
        { icon: EyeOffIcon, text: items.access },
        { icon: ServerIcon, text: items.hosting },
        { icon: FingerprintIcon, text: items.signIn, issuer: true },
        { icon: CodeXmlIcon, text: items.openSource, code: true },
    ];
    const read = [
        { href: '/juridisch/privacyverklaring', label: t.pages.privacy },
        { href: '/juridisch/verwerkersovereenkomst', label: t.pages.processing },
        { href: '/juridisch/model-dpia', label: t.pages.modelDpia },
        { href: '/juridisch/model-privacyverklaring', label: t.pages.modelPrivacy },
        { href: '/juridisch/model-register', label: t.pages.modelRegister },
        { href: '/juridisch/kwetsbaarheid-melden', label: t.pages.vulnerability },
    ];

    return (
        <SiteLayout publisher={publisher}>
            <PageTitle title={t.pages.security} lead={t.securityPage.lead} />
            <div className="mx-auto flex max-w-6xl flex-col gap-16 px-6 py-16 lg:py-24">
                <ul className="grid gap-4 md:grid-cols-2">
                    {safeguards.map(({ icon, text: [title, body], issuer, code }) => (
                        <Item key={title} variant="outline" className="items-start bg-card p-5" render={<li />}>
                            <ItemMedia>
                                <IconTile icon={icon} />
                            </ItemMedia>
                            <ItemContent className="gap-1.5">
                                <ItemTitle className="line-clamp-none text-lg font-bold">
                                    <h2>{title}</h2>
                                </ItemTitle>
                                <ItemDescription className="line-clamp-none text-base">{body}</ItemDescription>
                                {issuer && (
                                    <p className="flex flex-wrap items-center gap-2 text-sm text-muted-foreground">
                                        {t.privacy.issuer}
                                        <Soon />
                                    </p>
                                )}
                                {code && (
                                    <a
                                        href={repository}
                                        className="self-start text-sm font-semibold text-primary underline underline-offset-4"
                                    >
                                        {t.openSource.github}
                                    </a>
                                )}
                            </ItemContent>
                        </Item>
                    ))}
                </ul>
                <section aria-labelledby="read" className="flex flex-col gap-5">
                    <h2 id="read" className="text-2xl font-extrabold tracking-tight">
                        {t.securityPage.read}
                    </h2>
                    <ul className="flex flex-wrap gap-3">
                        {read.map(({ href, label }) => (
                            <li key={href}>
                                <Link
                                    href={href}
                                    className={buttonVariants({ variant: 'outline', size: 'lg', className: 'px-4' })}
                                >
                                    {label}
                                    <ArrowRightIcon data-icon="inline-end" aria-hidden="true" />
                                </Link>
                            </li>
                        ))}
                    </ul>
                </section>
            </div>
        </SiteLayout>
    );
}
