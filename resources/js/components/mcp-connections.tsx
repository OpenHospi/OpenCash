// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router } from '@inertiajs/react';
import { BotIcon } from 'lucide-react';

import {
    AlertDialog,
    AlertDialogAction,
    AlertDialogCancel,
    AlertDialogContent,
    AlertDialogDescription,
    AlertDialogFooter,
    AlertDialogHeader,
    AlertDialogTitle,
    AlertDialogTrigger,
} from '@/components/ui/alert-dialog';
import { Button } from '@/components/ui/button';
import { Item, ItemActions, ItemContent, ItemDescription, ItemGroup, ItemMedia, ItemTitle } from '@/components/ui/item';
import { useFormat, useMessages } from '@/lang';

type Scope = 'declaraties' | 'boekhouding:lezen' | 'boekhouding:schrijven';

/** An MCP client connected as a user, as `McpConnection` in `src/models/mcp_grant.rs` sends it. */
export interface McpConnection {
    id: number;
    /** The user it acts for, in the vereniging's list only. */
    user: string | null;
    client: string;
    host: string;
    scopes: Scope[];
    connectedAt: string;
    lastUsedAt: string;
}

/** The connected clients, each with what it may do and, for who may end it, Intrekken. */
export function McpConnections({
    connections,
    label,
    canRevoke = true,
}: {
    connections: McpConnection[];
    label: string;
    /** False for a reader of the vereniging's list, who ends nothing. */
    canRevoke?: boolean;
}) {
    const t = useMessages();
    const a = t.myAccount.apps;
    const { date, dateTime } = useFormat();

    return (
        <ItemGroup className="gap-2" aria-label={label}>
            {connections.map((connection) => (
                <Item key={connection.id} variant="outline">
                    <ItemMedia variant="icon">
                        <BotIcon />
                    </ItemMedia>
                    <ItemContent className="min-w-0">
                        <ItemTitle className="flex-wrap">
                            {connection.client}
                            <span className="font-normal text-muted-foreground">{connection.host}</span>
                        </ItemTitle>
                        <ItemDescription className="line-clamp-none">
                            {connection.user && (
                                <>
                                    {a.by(connection.user)}
                                    <br />
                                </>
                            )}
                            {connection.scopes.map((scope) => a.scopes[scope]).join(' · ')}
                            <br />
                            {a.connected(date(connection.connectedAt))} · {a.used(dateTime(connection.lastUsedAt))}
                        </ItemDescription>
                    </ItemContent>
                    {canRevoke && (
                        <ItemActions>
                            <Revoke connection={connection} />
                        </ItemActions>
                    )}
                </Item>
            ))}
        </ItemGroup>
    );
}

function Revoke({ connection }: { connection: McpConnection }) {
    const t = useMessages();
    const a = t.myAccount.apps;

    return (
        <AlertDialog>
            <AlertDialogTrigger
                render={<Button variant="outline" size="sm" aria-label={`${a.revoke}: ${connection.client}`} />}
            >
                {a.revoke}
            </AlertDialogTrigger>
            <AlertDialogContent>
                <AlertDialogHeader>
                    <AlertDialogTitle>{a.revokeTitle}</AlertDialogTitle>
                    <AlertDialogDescription>{a.revokeLine(connection.client)}</AlertDialogDescription>
                </AlertDialogHeader>
                <AlertDialogFooter>
                    <AlertDialogCancel>{t.common.cancel}</AlertDialogCancel>
                    <AlertDialogAction
                        variant="destructive"
                        onClick={() => router.delete(`/mcp-grants/${connection.id}`, { preserveScroll: true })}
                    >
                        {a.revoke}
                    </AlertDialogAction>
                </AlertDialogFooter>
            </AlertDialogContent>
        </AlertDialog>
    );
}
