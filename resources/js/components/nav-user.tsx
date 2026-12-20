// SPDX-FileCopyrightText: shadcn
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, usePage } from '@inertiajs/react';
import {
    ChevronsUpDownIcon,
    LanguagesIcon,
    LogOutIcon,
    MessageSquareWarningIcon,
    MonitorIcon,
    MonitorSmartphoneIcon,
    MoonIcon,
    SunIcon,
    SunMoonIcon,
    UserRoundCogIcon,
} from 'lucide-react';

import { LanguageRadioGroup } from '@/components/LanguageSwitch';
import { Avatar, AvatarFallback } from '@/components/ui/avatar';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuGroup,
    DropdownMenuItem,
    DropdownMenuLabel,
    DropdownMenuRadioGroup,
    DropdownMenuRadioItem,
    DropdownMenuSeparator,
    DropdownMenuSub,
    DropdownMenuSubContent,
    DropdownMenuSubTrigger,
    DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { SidebarMenu, SidebarMenuButton, SidebarMenuItem, useSidebar } from '@/components/ui/sidebar';
import { isTheme, themes, useTheme } from '@/components/theme-provider';
import { canReport, reportProblem } from '@/feedback';
import { useMessages } from '@/lang';

const themeIcons = { system: MonitorIcon, light: SunIcon, dark: MoonIcon };

// shadcn/ui block sidebar-07's user menu, with what OpenCash offers: the user's own settings, the
// language, the theme, signing out here and, where the frame offers it, on every device.
export function NavUser({
    user,
    account,
    onSignOut,
    onSignOutEverywhere,
    report = false,
}: {
    /** The first line names the person, the second their e-mail address or role. */
    user: { name: string; email: string };
    account: string | null;
    onSignOut: () => void;
    onSignOutEverywhere?: () => void;
    /** Offers "Probleem melden", in the app of a vereniging. */
    report?: boolean;
}) {
    const t = useMessages();
    const { isMobile } = useSidebar();
    const { theme, setTheme } = useTheme();
    const path = usePage().url.split('?')[0];
    const onAccount = account !== null && (path === account || path.startsWith(`${account}/`));
    const initials = user.name
        .split(/\s+/)
        .map((word) => word.charAt(0))
        .join('')
        .slice(0, 2)
        .toUpperCase();
    const person = (
        <>
            <Avatar>
                <AvatarFallback>{initials}</AvatarFallback>
            </Avatar>
            <div className="grid flex-1 text-left text-sm leading-tight">
                <span className="truncate font-medium">{user.name}</span>
                <span className="truncate text-xs">{user.email}</span>
            </div>
        </>
    );

    return (
        <SidebarMenu>
            <SidebarMenuItem>
                <DropdownMenu>
                    <DropdownMenuTrigger
                        render={<SidebarMenuButton size="lg" isActive={onAccount} className="aria-expanded:bg-muted" />}
                    >
                        {person}
                        <ChevronsUpDownIcon className="ml-auto size-4" />
                    </DropdownMenuTrigger>
                    <DropdownMenuContent
                        className="w-fit"
                        side={isMobile ? 'bottom' : 'right'}
                        align="end"
                        sideOffset={4}
                    >
                        <DropdownMenuGroup>
                            <DropdownMenuLabel className="p-0 font-normal">
                                <div className="flex items-center gap-2 px-1 py-1.5 text-left text-sm">{person}</div>
                            </DropdownMenuLabel>
                        </DropdownMenuGroup>
                        <DropdownMenuSeparator />
                        {account && (
                            <DropdownMenuItem render={<Link href={account} />}>
                                <UserRoundCogIcon />
                                {t.userMenu.account}
                            </DropdownMenuItem>
                        )}
                        <DropdownMenuSub>
                            <DropdownMenuSubTrigger>
                                <LanguagesIcon />
                                {t.myAccount.language}
                            </DropdownMenuSubTrigger>
                            <DropdownMenuSubContent>
                                <LanguageRadioGroup />
                            </DropdownMenuSubContent>
                        </DropdownMenuSub>
                        <DropdownMenuSub>
                            <DropdownMenuSubTrigger>
                                <SunMoonIcon />
                                {t.myAccount.theme}
                            </DropdownMenuSubTrigger>
                            <DropdownMenuSubContent>
                                <DropdownMenuRadioGroup
                                    value={theme}
                                    onValueChange={(value: string) => isTheme(value) && setTheme(value)}
                                >
                                    {themes.map((option) => {
                                        const Icon = themeIcons[option];
                                        return (
                                            <DropdownMenuRadioItem key={option} value={option} closeOnClick>
                                                <Icon />
                                                {t.myAccount.themes[option]}
                                            </DropdownMenuRadioItem>
                                        );
                                    })}
                                </DropdownMenuRadioGroup>
                            </DropdownMenuSubContent>
                        </DropdownMenuSub>
                        {report && canReport() && (
                            <DropdownMenuItem onClick={() => void reportProblem(t.feedback)}>
                                <MessageSquareWarningIcon />
                                {t.userMenu.report}
                            </DropdownMenuItem>
                        )}
                        <DropdownMenuSeparator />
                        <DropdownMenuItem onClick={onSignOut}>
                            <LogOutIcon />
                            {t.session.signOut}
                        </DropdownMenuItem>
                        {onSignOutEverywhere && (
                            <DropdownMenuItem onClick={onSignOutEverywhere}>
                                <MonitorSmartphoneIcon />
                                {t.session.endAll}
                            </DropdownMenuItem>
                        )}
                    </DropdownMenuContent>
                </DropdownMenu>
            </SidebarMenuItem>
        </SidebarMenu>
    );
}
