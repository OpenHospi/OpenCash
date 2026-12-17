// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Head, Link, router } from '@inertiajs/react';
import { LogOutIcon, ShieldIcon } from 'lucide-react';
import type { ReactNode } from 'react';

import mark from '../../../assets/brand/opencash-mark.svg';
import { LanguageSwitch } from '@/components/LanguageSwitch';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { useMessages } from '@/lang';

/** The person signed in to the admin dashboard, as the server shows them to themselves. */
export interface AdminPerson {
    email: string;
    role: 'support' | 'bestuur';
}

/** The OpenCash team's own frame: the mark, the metadata-only badge, the role and sign-out. */
export function AdminFrame({
    title,
    base,
    admin,
    children,
}: {
    title: string;
    /** Where the dashboard's pages start: `` on its own host, `/admin` on a local server. */
    base: string;
    admin: AdminPerson;
    children: ReactNode;
}) {
    const t = useMessages();
    const a = t.admin;

    return (
        <>
            <Head title={title} />
            <a
                href="#main"
                className="sr-only focus:not-sr-only focus:fixed focus:top-2 focus:left-2 focus:z-50 focus:rounded-md focus:bg-background focus:p-2"
            >
                {t.layout.skip}
            </a>
            <header className="flex min-h-14 flex-wrap items-center gap-3 border-b px-4 py-2">
                <Link href={`${base}/`} className="flex items-center gap-2 font-semibold">
                    <img src={mark} alt="" className="size-7" />
                    {a.title}
                </Link>
                <Badge variant="outline" className="h-auto whitespace-normal">
                    <ShieldIcon />
                    {a.metadataOnly}
                </Badge>
                <div className="ml-auto flex flex-wrap items-center gap-3">
                    <span className="text-sm text-muted-foreground">
                        {admin.email} · {a.roles[admin.role]}
                    </span>
                    <LanguageSwitch />
                    <Button variant="outline" size="sm" onClick={() => router.delete(`${base}/sign-in`)}>
                        <LogOutIcon data-icon="inline-start" />
                        {a.signOut}
                    </Button>
                </div>
            </header>
            <main id="main" tabIndex={-1} className="flex flex-col gap-6 p-4 md:p-6">
                {children}
            </main>
        </>
    );
}
