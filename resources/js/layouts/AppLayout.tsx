// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { usePage } from '@inertiajs/react';
import * as Sentry from '@sentry/react';
import { type ReactNode, useEffect } from 'react';

import { AppSidebar, type Shell } from '@/components/app-sidebar';
import { SidebarInset, SidebarProvider } from '@/components/ui/sidebar';
import { TooltipProvider } from '@/components/ui/tooltip';
import { useSessionWatch } from '@/hooks/use-session-watch';
import { useMessages } from '@/lang';

/**
 * Frames every page of the app with shadcn/ui block sidebar-07: skip link, sidebar and `main`; each
 * page brings its header through `Page`. The frame is one screen high, so `main` scrolls under its
 * sticky header and the sidebar keeps its own scroll.
 */
export function AppLayout({ children }: { children: ReactNode }) {
    const t = useMessages();
    const { shell } = usePage<{ shell: Shell }>().props;
    useSessionWatch();
    useEffect(() => Sentry.setUser({ id: shell.user.id }), [shell.user.id]);

    return (
        <TooltipProvider>
            <SidebarProvider className="h-svh overflow-hidden">
                <a
                    href="#main"
                    className="sr-only focus:not-sr-only focus:fixed focus:top-2 focus:left-2 focus:z-50 focus:rounded-md focus:bg-background focus:p-2"
                >
                    {t.layout.skip}
                </a>
                <AppSidebar shell={shell} />
                <SidebarInset id="main" tabIndex={-1} className="overflow-y-auto">
                    {children}
                </SidebarInset>
            </SidebarProvider>
        </TooltipProvider>
    );
}
