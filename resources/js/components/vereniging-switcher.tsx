// SPDX-FileCopyrightText: shadcn
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router, usePage } from '@inertiajs/react';
import { CheckIcon, ChevronsUpDownIcon } from 'lucide-react';

import mark from '../../../assets/brand/opencash-mark.svg';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuGroup,
    DropdownMenuItem,
    DropdownMenuLabel,
    DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { SidebarMenu, SidebarMenuButton, SidebarMenuItem, useSidebar } from '@/components/ui/sidebar';
import { VerenigingAvatar } from '@/components/vereniging-avatar';
import { useMessages } from '@/lang';

/** A vereniging where the signed-in address has an account that can sign in. */
export interface Membership {
    id: number;
    name: string;
    /** The vereniging's approved logo, if any. */
    logo: string | null;
    /** The vereniging this session is in. */
    current: boolean;
}

// shadcn/ui block sidebar-07's TeamSwitcher: the current vereniging, and a menu with the other
// verenigingen of the same address. A switch to one this session did not sign in to asks its own
// sign-in first; the server decides.
export function VerenigingSwitcher({ current, logo }: { current: string; logo: string | null }) {
    const t = useMessages();
    const { isMobile } = useSidebar();
    const verenigingen = usePage().props.memberships ?? [];
    const name = (
        <>
            <img src={logo ?? mark} alt="" className="size-8 shrink-0 rounded-md" />
            <div className="grid flex-1 text-left text-sm leading-tight">
                <span className="truncate font-semibold">{current}</span>
                <span className="truncate text-xs">OpenCash</span>
            </div>
        </>
    );

    if (verenigingen.length < 2) {
        return (
            <SidebarMenu>
                <SidebarMenuItem>
                    <SidebarMenuButton size="lg" render={<div />}>
                        {name}
                    </SidebarMenuButton>
                </SidebarMenuItem>
            </SidebarMenu>
        );
    }

    return (
        <SidebarMenu>
            <SidebarMenuItem>
                <DropdownMenu>
                    <DropdownMenuTrigger render={<SidebarMenuButton size="lg" className="aria-expanded:bg-muted" />}>
                        {name}
                        <span className="sr-only">{t.switcher.switch}</span>
                        <ChevronsUpDownIcon className="ml-auto size-4" aria-hidden="true" />
                    </DropdownMenuTrigger>
                    <DropdownMenuContent
                        className="min-w-56"
                        align="start"
                        side={isMobile ? 'bottom' : 'right'}
                        sideOffset={4}
                    >
                        <DropdownMenuGroup>
                            <DropdownMenuLabel className="text-xs text-muted-foreground">
                                {t.switcher.title}
                            </DropdownMenuLabel>
                            {verenigingen.map((vereniging) => {
                                const here = vereniging.current;
                                return (
                                    <DropdownMenuItem
                                        key={vereniging.id}
                                        className="gap-2 p-2"
                                        onClick={() =>
                                            here || router.post('/vereniging-switches', { vereniging: vereniging.id })
                                        }
                                    >
                                        <VerenigingAvatar name={vereniging.name} logo={vereniging.logo} size="sm" />
                                        <span className="flex-1 truncate">{vereniging.name}</span>
                                        {here && <CheckIcon className="size-4" aria-label={t.switcher.current} />}
                                    </DropdownMenuItem>
                                );
                            })}
                        </DropdownMenuGroup>
                    </DropdownMenuContent>
                </DropdownMenu>
            </SidebarMenuItem>
        </SidebarMenu>
    );
}
