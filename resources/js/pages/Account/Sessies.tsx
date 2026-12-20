// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router, usePage } from '@inertiajs/react';
import { MonitorSmartphoneIcon } from 'lucide-react';
import { useState } from 'react';

import { AccountLayout } from '@/components/account-layout';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Item, ItemContent, ItemDescription, ItemGroup, ItemMedia, ItemTitle } from '@/components/ui/item';
import { useFormat, useMessages } from '@/lang';

interface Session {
    /** The platform and the browser the session's last request reported; null when it named none. */
    platform: string | null;
    browser: string | null;
    lastActive: string;
    current: boolean;
}

/** Where the user is signed in, this browser first marked, with ending every other session. */
export default function Sessies({ sessions }: { sessions: Session[] }) {
    const m = useMessages().myAccount;
    const { dateTime } = useFormat();
    const ended = usePage().flash.endedOthers === true;
    const [busy, setBusy] = useState(false);
    const others = sessions.some((session) => !session.current);

    function endOthers() {
        setBusy(true);
        router.delete('/sessions/others', { preserveScroll: true, onFinish: () => setBusy(false) });
    }

    return (
        <AccountLayout current="sessies">
            <ItemGroup className="gap-2" aria-label={m.sessionsCaption}>
                {sessions.map((session, index) => (
                    <Item key={index} variant="outline">
                        <ItemMedia variant="icon">
                            <MonitorSmartphoneIcon />
                        </ItemMedia>
                        <ItemContent className="min-w-0">
                            <ItemTitle className="flex-wrap">
                                {[session.platform, session.browser].filter(Boolean).join(' · ') || m.unknownDevice}
                                {session.current && <Badge variant="secondary">{m.thisDevice}</Badge>}
                            </ItemTitle>
                            <ItemDescription>{m.lastActive(dateTime(session.lastActive))}</ItemDescription>
                        </ItemContent>
                    </Item>
                ))}
            </ItemGroup>
            <p role="status" className="empty:hidden">
                {ended ? m.endedOthers : !others ? m.onlyHere : ''}
            </p>
            {others && (
                <Button variant="destructive" className="self-start" disabled={busy} onClick={endOthers}>
                    {m.endOthers}
                </Button>
            )}
        </AccountLayout>
    );
}
