// SPDX-FileCopyrightText: shadcn
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, router } from '@inertiajs/react';
import { Building2Icon, HardDriveIcon, ImageIcon, InboxIcon } from 'lucide-react';

import mark from '../../../assets/brand/opencash-mark.svg';
import { NavUser } from '@/components/nav-user';
import {
    Sidebar,
    SidebarContent,
    SidebarFooter,
    SidebarGroup,
    SidebarHeader,
    SidebarMenu,
    SidebarMenuBadge,
    SidebarMenuButton,
    SidebarMenuItem,
    SidebarRail,
} from '@/components/ui/sidebar';
import { useMessages } from '@/lang';

/** The person signed in to the admin dashboard, as the server shows them to themselves. */
export interface AdminPerson {
    email: string;
    role: 'support' | 'bestuur';
}

/** The pages of the admin dashboard in its sidebar. */
export type AdminSection = 'verenigingen' | 'aanmeldingen' | 'logos' | 'opslag';

// shadcn/ui block sidebar-07 as the app uses it, for the OpenCash team: the dashboard's lists and
// the admin's own menu.
export function AdminSidebar({
    base,
    admin,
    section,
    pendingCount,
    logoCount,
}: {
    base: string;
    admin: AdminPerson;
    section: AdminSection;
    /** The signups waiting for review, which every admin page passes. */
    pendingCount: number;
    /** The logos waiting for the team's decision, which every admin page passes. */
    logoCount: number;
}) {
    const t = useMessages();
    const a = t.admin;
    const items = [
        { key: 'verenigingen', href: `${base}/`, label: a.verenigingen, Icon: Building2Icon, count: 0 },
        { key: 'aanmeldingen', href: `${base}/aanmeldingen`, label: a.queue, Icon: InboxIcon, count: pendingCount },
        { key: 'logos', href: `${base}/logos`, label: a.logos, Icon: ImageIcon, count: logoCount },
        { key: 'opslag', href: `${base}/opslag`, label: a.storage, Icon: HardDriveIcon, count: 0 },
    ] as const;

    return (
        <Sidebar collapsible="icon">
            <SidebarHeader>
                <SidebarMenu>
                    <SidebarMenuItem>
                        <SidebarMenuButton size="lg" render={<Link href={`${base}/`} />}>
                            <img src={mark} alt="" className="size-8 shrink-0" />
                            <span className="truncate font-semibold">{a.title}</span>
                        </SidebarMenuButton>
                    </SidebarMenuItem>
                </SidebarMenu>
            </SidebarHeader>
            <SidebarContent>
                <nav aria-label={t.layout.navigation} className="contents">
                    <SidebarGroup>
                        <SidebarMenu>
                            {items.map(({ key, href, label, Icon, count }) => (
                                <SidebarMenuItem key={key}>
                                    <SidebarMenuButton
                                        render={
                                            <Link href={href} aria-current={section === key ? 'page' : undefined} />
                                        }
                                        isActive={section === key}
                                        tooltip={label}
                                    >
                                        <Icon />
                                        {count > 0 && <span className="sr-only">{t.ui.withCount(label, count)}</span>}
                                        <span aria-hidden={count > 0 || undefined}>{label}</span>
                                    </SidebarMenuButton>
                                    {count > 0 && <SidebarMenuBadge aria-hidden>{count}</SidebarMenuBadge>}
                                </SidebarMenuItem>
                            ))}
                        </SidebarMenu>
                    </SidebarGroup>
                </nav>
            </SidebarContent>
            <SidebarFooter>
                <NavUser
                    user={{ name: admin.email, email: a.roles[admin.role] }}
                    account={null}
                    onSignOut={() => router.delete(`${base}/sign-in`)}
                />
            </SidebarFooter>
            <SidebarRail />
        </Sidebar>
    );
}
