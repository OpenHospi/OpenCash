// SPDX-FileCopyrightText: shadcn
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only AND MIT

import { Link, usePage } from '@inertiajs/react';
import {
    BookOpenTextIcon,
    CalendarRangeIcon,
    LayoutDashboardIcon,
    ListTreeIcon,
    NotebookPenIcon,
    UsersIcon,
} from 'lucide-react';

import mark from '../../../assets/brand/opencash-mark.svg';
import { NavUser } from '@/components/nav-user';
import {
    Sidebar,
    SidebarContent,
    SidebarFooter,
    SidebarGroup,
    SidebarHeader,
    SidebarMenu,
    SidebarMenuButton,
    SidebarMenuItem,
    SidebarRail,
} from '@/components/ui/sidebar';
import { useMessages } from '@/lang';
import type { Messages } from '@/lang/nl';

/** Describes the frame as the server shares it: the vereniging, the user and what the user may open. */
export interface Shell {
    vereniging: string;
    user: { name: string; email: string };
    navigation: { href: string; page: keyof Messages['navigation'] }[];
}

const icons = {
    overzicht: LayoutDashboardIcon,
    boekingen: NotebookPenIcon,
    grootboek: BookOpenTextIcon,
    kostenplaatsen: UsersIcon,
    rekeningschema: ListTreeIcon,
    boekjaren: CalendarRangeIcon,
};

// shadcn/ui block sidebar-07: the vereniging where the block has its team switcher (an account
// belongs to one vereniging), the pages the server allows, and the user menu at the bottom.
export function AppSidebar({ shell }: { shell: Shell }) {
    const t = useMessages();
    // The page's path, without a query, picks the current item.
    const path = usePage().url.split('?')[0];

    return (
        <Sidebar collapsible="icon">
            <SidebarHeader>
                <SidebarMenu>
                    <SidebarMenuItem>
                        <SidebarMenuButton size="lg" render={<div />}>
                            <img src={mark} alt="" className="size-8 shrink-0" />
                            <div className="grid flex-1 text-left text-sm leading-tight">
                                <span className="truncate font-semibold">{shell.vereniging}</span>
                                <span className="truncate text-xs">OpenCash</span>
                            </div>
                        </SidebarMenuButton>
                    </SidebarMenuItem>
                </SidebarMenu>
            </SidebarHeader>
            <SidebarContent>
                <SidebarGroup>
                    <nav aria-label={t.layout.navigation}>
                        <SidebarMenu>
                            {shell.navigation.map((item) => {
                                const Icon = icons[item.page];
                                const current = path === item.href;
                                return (
                                    <SidebarMenuItem key={item.href}>
                                        <SidebarMenuButton
                                            render={
                                                <Link href={item.href} aria-current={current ? 'page' : undefined} />
                                            }
                                            isActive={current}
                                            tooltip={t.navigation[item.page]}
                                        >
                                            <Icon />
                                            <span>{t.navigation[item.page]}</span>
                                        </SidebarMenuButton>
                                    </SidebarMenuItem>
                                );
                            })}
                        </SidebarMenu>
                    </nav>
                </SidebarGroup>
            </SidebarContent>
            <SidebarFooter>
                <NavUser user={shell.user} />
            </SidebarFooter>
            <SidebarRail />
        </Sidebar>
    );
}
