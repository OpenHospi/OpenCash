// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

import { AppSidebar, type Shell } from '@/components/app-sidebar';
import { Separator } from '@/components/ui/separator';
import { SidebarInset, SidebarProvider, SidebarTrigger } from '@/components/ui/sidebar';
import { TooltipProvider } from '@/components/ui/tooltip';
import { useMessages } from '@/lang';

/** Frames every page of the app with shadcn/ui block sidebar-07: skip link, sidebar, top bar and `main`. */
export function AppLayout({ children }: { children: ReactNode }) {
    const t = useMessages();
    const { shell } = usePage<{ shell: Shell }>().props;

    return (
        <TooltipProvider>
            <SidebarProvider>
                <a
                    href="#main"
                    className="sr-only focus:not-sr-only focus:fixed focus:top-2 focus:left-2 focus:z-50 focus:rounded-md focus:bg-background focus:p-2"
                >
                    {t.layout.skip}
                </a>
                <AppSidebar shell={shell} />
                <SidebarInset id="main" tabIndex={-1}>
                    <header className="flex h-16 shrink-0 items-center gap-2 border-b px-4 transition-[width,height] ease-linear group-has-data-[collapsible=icon]/sidebar-wrapper:h-12">
                        <SidebarTrigger className="-ml-1" />
                        <Separator orientation="vertical" className="mr-2 data-vertical:h-4 data-vertical:self-auto" />
                        <span className="truncate font-semibold">{shell.vereniging}</span>
                    </header>
                    <div className="flex flex-1 flex-col gap-6 p-4 md:p-6">{children}</div>
                </SidebarInset>
            </SidebarProvider>
        </TooltipProvider>
    );
}
