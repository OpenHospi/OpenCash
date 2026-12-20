// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link } from '@inertiajs/react';
import { ArrowRightIcon, BookOpenIcon, BugIcon, MailIcon, ShieldAlertIcon, type LucideIcon } from 'lucide-react';
import type { ReactNode } from 'react';

import { IconTile, PageTitle, SiteLayout, repository, type Publisher } from '@/components/site';
import { useMessages } from '@/lang';

const action = 'inline-flex items-center gap-1.5 self-start font-semibold text-primary underline underline-offset-4';

/** Names the ways to reach OpenCash; there is no contact form, so no new personal data is collected. */
export default function Contact({ publisher, signupsOpen }: { publisher: Publisher; signupsOpen: boolean }) {
    const t = useMessages().site;
    const page = t.contactPage;
    const arrow = <ArrowRightIcon className="size-4" aria-hidden="true" />;
    const ways: { id: string; icon: LucideIcon; text: string[]; link: ReactNode }[] = [
        ...(publisher.email
            ? [
                  {
                      id: 'email',
                      icon: MailIcon,
                      text: page.email,
                      link: (
                          <a href={`mailto:${publisher.email}`} className={action}>
                              {publisher.email}
                          </a>
                      ),
                  },
              ]
            : []),
        {
            id: 'github',
            icon: BugIcon,
            text: page.github,
            link: (
                <a href={`${repository}/issues/new/choose`} className={action}>
                    {page.githubLink}
                    {arrow}
                </a>
            ),
        },
        {
            id: 'manual',
            icon: BookOpenIcon,
            text: page.manual,
            link: (
                <a href={t.pages.manualUrl} className={action}>
                    docs.opencash.nl
                    {arrow}
                </a>
            ),
        },
        {
            id: 'security',
            icon: ShieldAlertIcon,
            text: page.security,
            link: (
                <Link href="/juridisch/kwetsbaarheid-melden" className={action}>
                    {t.pages.vulnerability}
                    {arrow}
                </Link>
            ),
        },
    ];

    return (
        <SiteLayout publisher={publisher} signupsOpen={signupsOpen}>
            <PageTitle title={t.pages.contact} />
            <ul className="mx-auto grid max-w-6xl gap-4 px-6 py-16 md:grid-cols-2 lg:py-24">
                {ways.map(({ id, icon, text: [title, body], link }) => (
                    <li key={id} className="flex flex-col gap-4 rounded-xl border bg-card p-6 sm:flex-row">
                        <IconTile icon={icon} />
                        <div className="flex min-w-0 flex-col gap-2">
                            <h2 className="text-lg font-bold hyphens-auto">{title}</h2>
                            <p className="text-muted-foreground">{body}</p>
                            {link}
                        </div>
                    </li>
                ))}
            </ul>
        </SiteLayout>
    );
}
