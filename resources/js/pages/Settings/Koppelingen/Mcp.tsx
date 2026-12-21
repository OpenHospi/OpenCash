// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router } from '@inertiajs/react';
import { useId, useState } from 'react';

import { Hint } from '@/components/hint';
import { type Integration, IntegrationPage } from '@/components/integration';
import { type McpConnection, McpConnections } from '@/components/mcp-connections';
import {
    AlertDialog,
    AlertDialogAction,
    AlertDialogCancel,
    AlertDialogContent,
    AlertDialogDescription,
    AlertDialogFooter,
    AlertDialogHeader,
    AlertDialogTitle,
} from '@/components/ui/alert-dialog';
import { Switch } from '@/components/ui/switch';
import { useMessages } from '@/lang';

interface Props {
    integration: Integration;
    /** Every connected client while the switch is on, for the penningmeester and the aspirant-penningmeester. */
    details: { connections: McpConnection[]; canRevoke: boolean } | null;
    canEdit: boolean;
}

// The MCP page of Koppelingen: the switch, which only the penningmeester turns, and every
// connected client of the vereniging (docs/ARCHITECTURE.md 4.15).
export default function Mcp({ integration, details, canEdit }: Props) {
    const t = useMessages();
    const m = t.koppelingen.mcp;
    const id = useId();
    const on = integration.status === 'connected';
    const [confirming, setConfirming] = useState(false);
    const [busy, setBusy] = useState(false);

    function save(next: boolean) {
        const options = { preserveScroll: true, onStart: () => setBusy(true), onFinish: () => setBusy(false) };
        if (next) {
            router.post(integration.action, {}, options);
        } else {
            router.delete(integration.action, options);
        }
    }

    return (
        <IntegrationPage integration={integration} canEdit={canEdit}>
            <div className="flex items-center gap-3">
                <Switch
                    checked={on}
                    disabled={!canEdit || busy}
                    aria-labelledby={`${id}-switch`}
                    onCheckedChange={(checked) => (checked ? save(true) : setConfirming(true))}
                />
                <h3 id={`${id}-switch`} className="font-medium">
                    {m.switch}
                </h3>
                <Hint text={m.switchHint} href={m.manualUrl} />
            </div>
            {details && (
                <section aria-labelledby={`${id}-connections`} className="flex flex-col gap-3">
                    <h3 id={`${id}-connections`} className="text-sm font-medium text-muted-foreground">
                        {m.connections}
                    </h3>
                    {details.connections.length > 0 ? (
                        <McpConnections
                            connections={details.connections}
                            label={m.connections}
                            canRevoke={details.canRevoke}
                        />
                    ) : (
                        <p className="text-sm text-muted-foreground">{m.none}</p>
                    )}
                </section>
            )}
            <AlertDialog open={confirming} onOpenChange={setConfirming}>
                <AlertDialogContent>
                    <AlertDialogHeader>
                        <AlertDialogTitle>{m.offTitle}</AlertDialogTitle>
                        <AlertDialogDescription>{m.offLine}</AlertDialogDescription>
                    </AlertDialogHeader>
                    <AlertDialogFooter>
                        <AlertDialogCancel>{t.common.cancel}</AlertDialogCancel>
                        <AlertDialogAction
                            variant="destructive"
                            onClick={() => {
                                setConfirming(false);
                                save(false);
                            }}
                        >
                            {m.off}
                        </AlertDialogAction>
                    </AlertDialogFooter>
                </AlertDialogContent>
            </AlertDialog>
        </IntegrationPage>
    );
}
