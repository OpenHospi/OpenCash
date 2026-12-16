// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { Drawer } from '@base-ui/react/drawer';
import { Menu } from '@base-ui/react/menu';
import { Link, router, usePage } from '@inertiajs/react';
import { useState, type ReactNode } from 'react';

import { useMessages } from '@/lang';
import type { Messages } from '@/lang/nl';

/** Describes the frame of the app as the server shares it: what the signed-in user may open. */
export interface Shell {
    vereniging: string;
    user: string;
    navigation: { href: string; page: keyof Messages['navigation'] }[];
}

/** Frames every page of the app: skip link, navigation (a drawer on a phone), user menu and the page's `main`. */
export function AppLayout({ children }: { children: ReactNode }) {
    const t = useMessages();
    const { props, url } = usePage<{ shell: Shell }>();
    const [drawerOpen, setDrawerOpen] = useState(false);

    const links = (
        <ul className="flex flex-col gap-1">
            {props.shell.navigation.map((item) => (
                <li key={item.href}>
                    <Link
                        href={item.href}
                        aria-current={url === item.href ? 'page' : undefined}
                        onClick={() => setDrawerOpen(false)}
                        className="block rounded-md px-3 py-2 font-semibold aria-[current=page]:bg-primary aria-[current=page]:text-on-primary"
                    >
                        {t.navigation[item.page]}
                    </Link>
                </li>
            ))}
        </ul>
    );

    return (
        <div className="min-h-screen md:grid md:grid-cols-[16rem_1fr]">
            <a
                href="#main"
                className="sr-only focus:not-sr-only focus:fixed focus:top-2 focus:left-2 focus:z-20 focus:bg-surface focus:p-2"
            >
                {t.layout.skip}
            </a>
            <nav aria-label={t.layout.navigation} className="hidden border-r bg-surface p-4 md:block">
                {links}
            </nav>
            <div className="min-w-0">
                <header className="flex items-center gap-3 border-b bg-surface px-4 py-2">
                    <Drawer.Root open={drawerOpen} onOpenChange={setDrawerOpen} swipeDirection="left">
                        <Drawer.Trigger className="btn-quiet md:hidden">{t.layout.menu}</Drawer.Trigger>
                        <Drawer.Portal>
                            <Drawer.Backdrop className="fixed inset-0 bg-ground/80" />
                            <Drawer.Viewport>
                                <Drawer.Popup className="fixed inset-y-0 left-0 flex w-72 max-w-full flex-col gap-4 bg-surface p-4">
                                    <Drawer.Title className="font-bold">{props.shell.vereniging}</Drawer.Title>
                                    <nav aria-label={t.layout.navigation}>{links}</nav>
                                    <Drawer.Close className="btn-quiet mt-auto">{t.layout.close}</Drawer.Close>
                                </Drawer.Popup>
                            </Drawer.Viewport>
                        </Drawer.Portal>
                    </Drawer.Root>
                    <p className="grow truncate font-bold">{props.shell.vereniging}</p>
                    <Menu.Root>
                        <Menu.Trigger className="btn-quiet">{props.shell.user}</Menu.Trigger>
                        <Menu.Portal>
                            <Menu.Positioner sideOffset={4} align="end" className="z-10">
                                <Menu.Popup className="rounded-md border bg-surface p-1 shadow-lg">
                                    <Menu.Item
                                        lang={t.language.other}
                                        onClick={() => router.put('/language', { locale: t.language.other })}
                                        className="cursor-pointer rounded-sm px-3 py-2 data-highlighted:bg-primary data-highlighted:text-on-primary"
                                    >
                                        {t.language.switch}
                                    </Menu.Item>
                                </Menu.Popup>
                            </Menu.Positioner>
                        </Menu.Portal>
                    </Menu.Root>
                </header>
                <main id="main" tabIndex={-1} className="p-4 md:p-6">
                    {children}
                </main>
            </div>
        </div>
    );
}
