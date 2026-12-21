// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { AccountLayout } from '@/components/account-layout';
import { Hint } from '@/components/hint';
import { type McpConnection, McpConnections } from '@/components/mcp-connections';
import { useMessages } from '@/lang';

/** The MCP clients connected as the user, each with Intrekken (docs/ARCHITECTURE.md 4.15). */
export default function Apps({ connections, endpoint }: { connections: McpConnection[]; endpoint: string }) {
    const t = useMessages();
    const a = t.myAccount.apps;

    return (
        <AccountLayout current="apps" action={<Hint text={a.hint(endpoint)} href={t.koppelingen.mcp.manualUrl} />}>
            {connections.length > 0 ? (
                <McpConnections connections={connections} label={a.caption} />
            ) : (
                <p className="text-sm text-muted-foreground">{a.none}</p>
            )}
        </AccountLayout>
    );
}
