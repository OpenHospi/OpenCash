// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link } from '@inertiajs/react';
import {
    ArrowRightIcon,
    CodeXmlIcon,
    DatabaseBackupIcon,
    EyeOffIcon,
    FingerprintIcon,
    LockKeyholeIcon,
    LogOutIcon,
    MapPinIcon,
    ScrollTextIcon,
    ShieldCheckIcon,
    UsersIcon,
    type LucideIcon,
} from 'lucide-react';

import { IconTile, PageTitle, SiteLayout, repository, type Publisher } from '@/components/site';
import { buttonVariants } from '@/components/ui/button';
import { Item, ItemContent, ItemDescription, ItemMedia, ItemTitle } from '@/components/ui/item';
import { useMessages } from '@/lang';

/** Shows how OpenCash keeps a vereniging's bookkeeping its own, with the texts behind it. */
export default function Security({ publisher, signupsOpen }: { publisher: Publisher; signupsOpen: boolean }) {
    const t = useMessages().site;
    const items = t.securityPage.items;
    const manual = (section: string) => `${t.securityPage.manual}#${section}`;
    const answers: { icon: LucideIcon; text: string[]; href: string }[] = [
        { icon: MapPinIcon, text: items.hosting, href: manual('hosting') },
        { icon: LockKeyholeIcon, text: items.encryption, href: manual('encryption') },
        { icon: EyeOffIcon, text: items.access, href: manual('team-access') },
        { icon: FingerprintIcon, text: items.signIn, href: manual('sign-in') },
        { icon: UsersIcon, text: items.roles, href: manual('roles') },
        { icon: DatabaseBackupIcon, text: items.backups, href: manual('backups') },
        { icon: ScrollTextIcon, text: items.audit, href: manual('audit-log') },
        { icon: LogOutIcon, text: items.leaving, href: manual('leaving') },
        { icon: ShieldCheckIcon, text: items.connection, href: manual('connection') },
        { icon: CodeXmlIcon, text: items.openSource, href: repository },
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
        <SiteLayout publisher={publisher} signupsOpen={signupsOpen}>
            <PageTitle title={t.pages.security} lead={t.securityPage.lead} />
            <div className="mx-auto flex max-w-6xl flex-col gap-16 px-6 py-16 lg:py-24">
                <ul className="grid gap-4 md:grid-cols-2">
                    {answers.map(({ icon, text: [title, body], href }) => (
                        <Item key={title} variant="outline" className="items-start bg-card p-5" render={<li />}>
                            <ItemMedia>
                                <IconTile icon={icon} />
                            </ItemMedia>
                            <ItemContent className="gap-1.5">
                                <ItemTitle className="line-clamp-none text-lg font-bold">
                                    <h2>{title}</h2>
                                </ItemTitle>
                                <ItemDescription className="line-clamp-none text-base">{body}</ItemDescription>
                                <a
                                    href={href}
                                    className="self-start text-sm font-semibold text-primary underline underline-offset-4"
                                >
                                    {href === repository ? (
                                        t.openSource.github
                                    ) : (
                                        <>
                                            {t.securityPage.readMore}
                                            <span className="sr-only">: {title}</span>
                                        </>
                                    )}
                                </a>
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
