// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { CloudIcon, InfoIcon, KeyRoundIcon } from 'lucide-react';

import { type RowAction, RowActions } from '@/components/row-actions';
import { Badge } from '@/components/ui/badge';
import { Item, ItemActions, ItemContent, ItemDescription, ItemGroup, ItemMedia, ItemTitle } from '@/components/ui/item';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip';
import { useFormat, useMessages } from '@/lang';

export interface Passkey {
    id: number;
    name: string;
    created: string;
    used: string | null;
    backedUp: boolean;
    /** The authenticator can never back it up (WebAuthn Level 3, 6.1, BE = 0). */
    deviceBound: boolean;
}

/** The user's passkeys, each with whether it can be backed up, its dates and its row actions. */
export function PasskeyList({
    passkeys,
    actions,
}: {
    passkeys: Passkey[];
    actions: (passkey: Passkey) => RowAction[];
}) {
    const t = useMessages();
    const m = t.myAccount;
    const { date } = useFormat();

    return (
        <ItemGroup className="gap-2" aria-label={m.passkeysCaption}>
            {passkeys.map((passkey) => (
                <Item key={passkey.id} variant="outline">
                    <ItemMedia variant="icon">{passkey.deviceBound ? <KeyRoundIcon /> : <CloudIcon />}</ItemMedia>
                    <ItemContent className="min-w-0">
                        <ItemTitle className="line-clamp-none max-w-full flex-wrap">
                            <span className="min-w-0 wrap-anywhere">{passkey.name}</span>
                            <Tooltip>
                                <TooltipTrigger
                                    render={<Badge variant="outline" className="font-normal" tabIndex={0} />}
                                >
                                    <InfoIcon />
                                    {passkey.deviceBound ? m.notBackedUp : passkey.backedUp ? m.backedUp : m.canBackUp}
                                </TooltipTrigger>
                                <TooltipContent>{m.backupWhy}</TooltipContent>
                            </Tooltip>
                        </ItemTitle>
                        <ItemDescription>
                            {m.created(date(passkey.created))} · {passkey.used ? m.used(date(passkey.used)) : m.unused}
                        </ItemDescription>
                    </ItemContent>
                    <ItemActions>
                        <RowActions name={passkey.name} actions={actions(passkey)} />
                    </ItemActions>
                </Item>
            ))}
        </ItemGroup>
    );
}
