// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { usePage } from '@inertiajs/react';

import type { Shell } from '@/components/app-sidebar';
import { Page } from '@/components/page';
import { Card, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { useMessages } from '@/lang';

// The home page after sign-in; what it shows of the books is #126.
export default function Home() {
    const t = useMessages();
    const { shell } = usePage<{ shell: Shell }>().props;

    return (
        <Page title={t.navigation.overzicht}>
            <Card>
                <CardHeader>
                    <CardTitle>{t.home.welcome(shell.user.name)}</CardTitle>
                    <CardDescription>{t.home.signedIn}</CardDescription>
                </CardHeader>
            </Card>
        </Page>
    );
}
