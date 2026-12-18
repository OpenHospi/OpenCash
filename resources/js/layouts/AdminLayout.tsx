// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Head, Link } from '@inertiajs/react';
import { ShieldIcon } from 'lucide-react';
import type { ReactNode } from 'react';

import { type AdminPerson, type AdminSection, AdminSidebar } from '@/components/admin-sidebar';
import { PageHeader } from '@/components/page';
import { Badge } from '@/components/ui/badge';
import {
    Breadcrumb,
    BreadcrumbItem,
    BreadcrumbLink,
    BreadcrumbList,
    BreadcrumbPage,
    BreadcrumbSeparator,
} from '@/components/ui/breadcrumb';
import { Separator } from '@/components/ui/separator';
import { SidebarInset, SidebarProvider, SidebarTrigger } from '@/components/ui/sidebar';
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from '@/components/ui/tooltip';
import { useMessages } from '@/lang';

/**
 * Frames every page of the admin dashboard as `AppLayout` frames the app: skip link, sidebar, the
 * top bar with the metadata-only badge, and the page's title.
 */
export function AdminLayout({
    title,
    base,
    admin,
    section,
    crumb,
    action,
    children,
}: {
    title: string;
    /** Where the dashboard's pages start: `` on its own host, `/admin` on a local server. */
    base: string;
    admin: AdminPerson;
    section: AdminSection;
    /** The list above the page in the breadcrumb. */
    crumb?: { label: string; href: string };
    /** The page's action at the right of its title. */
    action?: ReactNode;
    children: ReactNode;
}) {
    const t = useMessages();
    const a = t.admin;

    return (
        <TooltipProvider>
            <SidebarProvider className="h-svh overflow-hidden">
                <Head title={title} />
                <a
                    href="#main"
                    className="sr-only focus:not-sr-only focus:fixed focus:top-2 focus:left-2 focus:z-50 focus:rounded-md focus:bg-background focus:p-2"
                >
                    {t.layout.skip}
                </a>
                <AdminSidebar base={base} admin={admin} section={section} />
                <SidebarInset id="main" tabIndex={-1} className="overflow-y-auto">
                    <header className="sticky top-0 z-10 flex h-16 shrink-0 items-center gap-2 border-b bg-background px-4 transition-[width,height] ease-linear group-has-data-[collapsible=icon]/sidebar-wrapper:h-12">
                        <SidebarTrigger className="-ml-1" />
                        <Separator orientation="vertical" className="mr-2 data-vertical:h-4 data-vertical:self-auto" />
                        <Breadcrumb className="min-w-0 flex-1">
                            <BreadcrumbList>
                                {crumb && (
                                    <>
                                        <BreadcrumbItem className="hidden md:block">
                                            <BreadcrumbLink render={<Link href={crumb.href} />}>
                                                {crumb.label}
                                            </BreadcrumbLink>
                                        </BreadcrumbItem>
                                        <BreadcrumbSeparator className="hidden md:block" />
                                    </>
                                )}
                                <BreadcrumbItem>
                                    <BreadcrumbPage className="truncate">{title}</BreadcrumbPage>
                                </BreadcrumbItem>
                            </BreadcrumbList>
                        </Breadcrumb>
                        <Tooltip>
                            <TooltipTrigger render={<Badge variant="outline" tabIndex={0} />}>
                                <ShieldIcon />
                                {a.metadataShort}
                            </TooltipTrigger>
                            <TooltipContent>{a.metadataOnly}</TooltipContent>
                        </Tooltip>
                    </header>
                    <div className="flex min-w-0 flex-1 flex-col gap-6 p-4 *:min-w-0 md:p-6">
                        <PageHeader title={title} actions={action} />
                        {children}
                    </div>
                </SidebarInset>
            </SidebarProvider>
        </TooltipProvider>
    );
}
