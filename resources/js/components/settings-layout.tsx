// SPDX-FileCopyrightText: shadcn
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, router } from '@inertiajs/react';
import { cn } from 'cn';
import type { ReactNode } from 'react';

import { Page, PageHeader, type Crumb } from '@/components/page';
import { buttonVariants } from '@/components/ui/button';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Separator } from '@/components/ui/separator';
import { useMessages } from '@/lang';

interface Props {
    title: string;
    /** The steps below the settings, down to this page. */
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
// with its title over a separator. On a phone more than one section is a select above the content.
export function SettingsLayout({ title, crumbs, sections, current, action, wide = false, children }: Props) {
    const t = useMessages();
    const section = sections.find((item) => item.href === current);
    const several = sections.length > 1;
    // The breadcrumb reads from the settings down: Instellingen › Koppelingen › Mollie.
    const trail = crumbs ?? [];
    const here = trail.at(-1)?.label ?? title;
    const above = trail.length > 0 ? [{ label: title, href: sections[0]?.href }, ...trail.slice(0, -1)] : [];

    return (
        <Page title={title} crumbs={above} here={here}>
            <Separator />
            <div className="flex flex-col gap-8 lg:flex-row lg:gap-12">
                <aside className="lg:w-1/5">
                    <nav aria-label={t.settings.sectionsLabel}>
                        {several && (
                            <Select
                                items={sections.map((item) => ({ value: item.href, label: item.label }))}
                                value={current}
                                onValueChange={(href) => href && href !== current && router.visit(href)}
                            >
                                <SelectTrigger aria-label={t.settings.sectionsLabel} className="w-full sm:hidden">
                                    <SelectValue />
                                </SelectTrigger>
                                <SelectContent>
                                    {sections.map((item) => (
                                        <SelectItem key={item.href} value={item.href}>
                                            {item.label}
                                        </SelectItem>
                                    ))}
                                </SelectContent>
                            </Select>
                        )}
                        <div
                            className={cn('flex-wrap gap-2 lg:flex-col lg:gap-1', several ? 'hidden sm:flex' : 'flex')}
                        >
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
                                        'justify-start',
                                    )}
                                >
                                    {item.label}
                                </Link>
                            ))}
                        </div>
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
