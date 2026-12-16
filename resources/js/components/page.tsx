// SPDX-FileCopyrightText: shadcn
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only AND MIT

import { Head, Link, usePage } from '@inertiajs/react';
import { EyeIcon, InfoIcon } from 'lucide-react';
import { Fragment, type ReactNode } from 'react';

import {
    Breadcrumb,
    BreadcrumbItem,
    BreadcrumbLink,
    BreadcrumbList,
    BreadcrumbPage,
    BreadcrumbSeparator,
} from '@/components/ui/breadcrumb';
import type { Shell } from '@/components/app-sidebar';
import { Alert, AlertAction, AlertDescription } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Separator } from '@/components/ui/separator';
import { SidebarTrigger } from '@/components/ui/sidebar';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip';
import { useFormat, useMessages } from '@/lang';

/** Names a step above the page in the breadcrumb; a group without a page of its own has no `href`. */
export interface Crumb {
    label: string;
    href?: string;
}

interface Props {
    title: string;
    crumbs?: Crumb[];
    /** The page's main action, at the right of the header. */
    action?: ReactNode;
    /** At most one short line under the title. */
    line?: ReactNode;
    children: ReactNode;
}

// The header of shadcn/ui block sidebar-07 (trigger, separator, breadcrumb) with the page's main
// action, then the page's title and content.
export function Page({ title, crumbs = [], action, line, children }: Props) {
    const t = useMessages();
    const { date } = useFormat();
    const { banner, readOnly } = usePage<{ shell: Shell }>().props.shell;
    const bannerText =
        banner &&
        (banner.kind === 'readonly'
            ? t.banner.readonly(date(banner.date))
            : banner.kind === 'leaving'
              ? t.banner.leaving(date(banner.date))
              : t.banner[banner.kind]);

    return (
        <>
            <Head title={title} />
            <header className="flex h-16 shrink-0 items-center gap-2 border-b px-4 transition-[width,height] ease-linear group-has-data-[collapsible=icon]/sidebar-wrapper:h-12">
                <SidebarTrigger className="-ml-1" />
                <Separator orientation="vertical" className="mr-2 data-vertical:h-4 data-vertical:self-auto" />
                <Breadcrumb className="min-w-0 flex-1">
                    <BreadcrumbList>
                        {crumbs.map((crumb) => (
                            <Fragment key={crumb.label}>
                                <BreadcrumbItem className="hidden md:block">
                                    {crumb.href ? (
                                        <BreadcrumbLink render={<Link href={crumb.href} />}>
                                            {crumb.label}
                                        </BreadcrumbLink>
                                    ) : (
                                        crumb.label
                                    )}
                                </BreadcrumbItem>
                                <BreadcrumbSeparator className="hidden md:block" />
                            </Fragment>
                        ))}
                        <BreadcrumbItem>
                            <BreadcrumbPage className="truncate">{title}</BreadcrumbPage>
                        </BreadcrumbItem>
                    </BreadcrumbList>
                </Breadcrumb>
                {readOnly && (
                    <Tooltip>
                        <TooltipTrigger render={<Badge variant="outline" tabIndex={0} />}>
                            <EyeIcon />
                            {t.common.readOnly}
                        </TooltipTrigger>
                        <TooltipContent>{t.common.readOnlyWhy[readOnly]}</TooltipContent>
                    </Tooltip>
                )}
                {action}
            </header>
            <div className="flex min-w-0 flex-1 flex-col gap-6 p-4 *:min-w-0 md:p-6">
                {banner && (
                    <Alert>
                        <InfoIcon />
                        <AlertDescription>{bannerText}</AlertDescription>
                        {(banner.kind === 'readonly' || banner.kind === 'leaving') && (
                            <AlertAction>
                                <Button
                                    size="sm"
                                    variant="outline"
                                    nativeButton={false}
                                    render={<Link href="/_fixtures/instellingen/export" />}
                                >
                                    {t.banner.export}
                                </Button>
                            </AlertAction>
                        )}
                    </Alert>
                )}
                <div className="flex flex-col gap-1">
                    <h1 className="text-2xl font-semibold tracking-tight">{title}</h1>
                    {line && <p className="text-muted-foreground">{line}</p>}
                </div>
                {children}
            </div>
        </>
    );
}
