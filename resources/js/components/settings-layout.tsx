// SPDX-FileCopyrightText: shadcn
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only AND MIT

import { Link } from '@inertiajs/react';
import { cn } from 'cn';
import type { ReactNode } from 'react';

import { Page, PageHeader, type Crumb } from '@/components/page';
import { buttonVariants } from '@/components/ui/button';
import { Separator } from '@/components/ui/separator';
import { useMessages } from '@/lang';

interface Props {
    title: string;
    crumbs?: Crumb[];
    sections: { href: string; label: string }[];
    current: string;
    /** The section's own action, next to its title. */
    action?: ReactNode;
    /** A section with a wide table takes the full width of the content. */
    wide?: boolean;
    children: ReactNode;
}

// The settings layout of shadcn/ui's forms example: the sections in a side nav, the current one
// with its title over a separator. On a phone the nav sits above the content and scrolls sideways.
export function SettingsLayout({ title, crumbs, sections, current, action, wide = false, children }: Props) {
    const t = useMessages();
    const section = sections.find((item) => item.href === current);

    return (
        <Page title={title} crumbs={crumbs}>
            <Separator />
            <div className="flex flex-col gap-8 lg:flex-row lg:gap-12">
                <aside className="-mx-4 overflow-x-auto px-4 lg:w-1/5 lg:px-0">
                    <nav aria-label={t.settings.sectionsLabel} className="flex gap-2 lg:flex-col lg:gap-1">
                        {sections.map((item) => (
                            <Link
                                key={item.href}
                                href={item.href}
                                aria-current={item.href === current ? 'page' : undefined}
                                className={cn(
                                    buttonVariants({ variant: 'ghost' }),
                                    // The ghost hover takes half the tint in dark; a nav item takes most of it.
                                    item.href === current
                                        ? 'bg-muted font-medium hover:bg-muted dark:hover:bg-muted'
                                        : 'dark:hover:bg-muted/70',
                                    'shrink-0 justify-start',
                                )}
                            >
                                {item.label}
                            </Link>
                        ))}
                    </nav>
                </aside>
                <div className={cn('flex min-w-0 flex-1 flex-col gap-6', !wide && 'lg:max-w-2xl')}>
                    <PageHeader level={2} title={section?.label ?? title} actions={action} />
                    <Separator />
                    {children}
                </div>
            </div>
        </Page>
    );
}
