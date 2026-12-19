// SPDX-FileCopyrightText: shadcn
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, usePage } from '@inertiajs/react';
import {
    CalendarCheckIcon,
    ChevronRightIcon,
    ComponentIcon,
    ContactIcon,
    FileTextIcon,
    LayoutDashboardIcon,
    NotebookPenIcon,
    PackageIcon,
    ReceiptIcon,
    ScaleIcon,
    SettingsIcon,
} from 'lucide-react';

import mark from '../../../assets/brand/opencash-mark.svg';
import { NavUser } from '@/components/nav-user';
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from '@/components/ui/collapsible';
import {
    Sidebar,
    SidebarContent,
    SidebarFooter,
    SidebarGroup,
    SidebarGroupLabel,
    SidebarHeader,
    SidebarMenu,
    SidebarMenuBadge,
    SidebarMenuButton,
    SidebarMenuItem,
    SidebarMenuSub,
    SidebarMenuSubButton,
    SidebarMenuSubItem,
    SidebarRail,
} from '@/components/ui/sidebar';
import { useMessages } from '@/lang';
import type { BoekjaarChoice } from '@/components/boekjaar-menu';
import type { Messages } from '@/lang/nl';
import { signOut } from '@/session';

type PageKey = keyof Messages['navigation'];

interface NavItem {
    href?: string;
    page: PageKey;
    /** Work waiting behind the item, counted by the server. */
    count?: number;
    children?: NavItem[];
}

/** Describes the frame as the server shares it: the vereniging, the user and what the user may open. */
export interface Shell {
    vereniging: string;
    /** The vereniging's newest logo, which its own members see before the team approves it. */
    logo: string | null;
    user: { name: string; email: string };
    /** The user's own settings, reached from the user menu. */
    account: string | null;
    /** Groups of pages; the `end` group stands at the bottom, above the user menu. */
    navigation: { group?: keyof Messages['navGroups']; end?: boolean; items: NavItem[] }[];
    /** The vereniging's status, when it limits what works. */
    banner: Banner | null;
    /** The role that reads everything and changes nothing, shown as "Alleen lezen" on every page. */
    readOnly: keyof Messages['common']['readOnlyWhy'] | null;
    /** The boekjaar every page shows, for whoever reads the books or every declaratie. */
    boekjaar: BoekjaarChoice | null;
}

/** A question of the OpenCash team on the signup, which the penningmeester answers. */
export interface ReviewQuestion {
    id: number;
    text: string;
    answered: boolean;
    canAnswer: boolean;
}

/** Names a status of the vereniging that limits the app: suspended with the stichting's reason, in review with the team's last question, rejected, rejected while its bezwaar runs, read-only before deletion, or leaving on a date. */
export type Banner =
    | { kind: 'suspended'; reason: string | null }
    /** `extract` says whether this user may upload the KvK extract that speeds the review up. */
    | { kind: 'pending'; question: ReviewQuestion | null; extract: boolean }
    | { kind: 'rejected'; reason: keyof Messages['admin']['reasons'] | null; date: string }
    /** Rejected while its bezwaar runs: `date` is the day the bezwaar came in, as nothing is deleted until the decision. */
    | { kind: 'objection'; reason: keyof Messages['admin']['reasons'] | null; date: string }
    | { kind: 'readonly'; date: string }
    | { kind: 'leaving'; date: string };

const icons: Partial<Record<PageKey, typeof LayoutDashboardIcon>> = {
    overzicht: LayoutDashboardIcon,
    boekingen: NotebookPenIcon,
    documenten: FileTextIcon,
    vasteActiva: PackageIcon,
    relaties: ContactIcon,
    declaraties: ReceiptIcon,
    rapporten: ScaleIcon,
    jaarafsluiting: CalendarCheckIcon,
    instellingen: SettingsIcon,
    onderdelen: ComponentIcon,
};

// shadcn/ui block sidebar-07: the vereniging where the block has its team switcher (an account
// belongs to one vereniging), the pages the server allows, and the user menu at the bottom. A page
// with sub-pages links itself and lists them under it; a group without a page of its own opens and
// closes, as the block's NavMain does.
export function AppSidebar({ shell }: { shell: Shell }) {
    const t = useMessages();
    // The page's path, without a query, picks the current item; a section page counts for its own.
    const path = usePage().url.split('?')[0];

    return (
        <Sidebar collapsible="icon">
            <SidebarHeader>
                <SidebarMenu>
                    <SidebarMenuItem>
                        <SidebarMenuButton size="lg" render={<div />}>
                            <img src={shell.logo ?? mark} alt="" className="size-8 shrink-0 rounded-md" />
                            <div className="grid flex-1 text-left text-sm leading-tight">
                                <span className="truncate font-semibold">{shell.vereniging}</span>
                                <span className="truncate text-xs">OpenCash</span>
                            </div>
                        </SidebarMenuButton>
                    </SidebarMenuItem>
                </SidebarMenu>
            </SidebarHeader>
            <SidebarContent>
                <nav aria-label={t.layout.navigation} className="contents">
                    {shell.navigation.map((group) => (
                        <SidebarGroup
                            key={group.group ?? (group.end ? 'end' : 'start')}
                            className={group.end ? 'mt-auto' : undefined}
                        >
                            {group.group && <SidebarGroupLabel>{t.navGroups[group.group]}</SidebarGroupLabel>}
                            <SidebarMenu>
                                {group.items.map((item) => (
                                    <NavEntry key={item.page} item={item} path={path} />
                                ))}
                            </SidebarMenu>
                        </SidebarGroup>
                    ))}
                </nav>
            </SidebarContent>
            <SidebarFooter>
                <NavUser
                    user={shell.user}
                    account={shell.account}
                    onSignOut={() => signOut('/sign-in')}
                    onSignOutEverywhere={() => signOut('/sessions')}
                />
            </SidebarFooter>
            <SidebarRail />
        </Sidebar>
    );
}

function NavEntry({ item, path }: { item: NavItem; path: string }) {
    const t = useMessages();
    const Icon = icons[item.page] ?? LayoutDashboardIcon;
    const label = t.navigation[item.page];
    const isCurrent = (href?: string) => href !== undefined && (path === href || path.startsWith(`${href}/`));
    const childCurrent = item.children?.some((child) => isCurrent(child.href)) ?? false;
    const current = isCurrent(item.href) && !childCurrent;
    const badge = item.count !== undefined && <SidebarMenuBadge aria-hidden>{item.count}</SidebarMenuBadge>;
    const counted = (entry: NavItem) =>
        entry.count === undefined ? t.navigation[entry.page] : t.ui.withCount(t.navigation[entry.page], entry.count);
    const children = item.children && (
        <SidebarMenuSub>
            {item.children.map((child) => (
                <SidebarMenuSubItem key={child.page}>
                    <SidebarMenuSubButton
                        render={
                            <Link href={child.href ?? ''} aria-current={isCurrent(child.href) ? 'page' : undefined} />
                        }
                        isActive={isCurrent(child.href)}
                    >
                        <span className="sr-only">{counted(child)}</span>
                        <span aria-hidden>{t.navigation[child.page]}</span>
                        {child.count !== undefined && (
                            <span aria-hidden className="ml-auto text-xs tabular-nums">
                                {child.count}
                            </span>
                        )}
                    </SidebarMenuSubButton>
                </SidebarMenuSubItem>
            ))}
        </SidebarMenuSub>
    );

    if (!item.href) {
        return (
            <Collapsible defaultOpen className="group/collapsible" render={<SidebarMenuItem />}>
                <CollapsibleTrigger render={<SidebarMenuButton tooltip={label} />}>
                    <Icon />
                    <span>{label}</span>
                    <ChevronRightIcon className="ml-auto transition-transform duration-200 group-data-open/collapsible:rotate-90" />
                </CollapsibleTrigger>
                {badge}
                <CollapsibleContent>{children}</CollapsibleContent>
            </Collapsible>
        );
    }
    return (
        <SidebarMenuItem>
            <SidebarMenuButton
                render={<Link href={item.href} aria-current={current ? 'page' : undefined} />}
                isActive={current}
                tooltip={label}
            >
                <Icon />
                <span className="sr-only">{counted(item)}</span>
                <span aria-hidden>{label}</span>
            </SidebarMenuButton>
            {badge}
            {children}
        </SidebarMenuItem>
    );
}
