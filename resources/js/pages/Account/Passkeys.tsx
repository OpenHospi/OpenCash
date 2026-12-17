// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router, usePage } from '@inertiajs/react';
import { CloudIcon, InfoIcon, KeyRoundIcon, PlusIcon, Trash2Icon } from 'lucide-react';
import { useState } from 'react';

import { RowActions, type RowDialog } from '@/components/row-actions';
import { SettingsLayout } from '@/components/settings-layout';
import { Alert, AlertDescription } from '@/components/ui/alert';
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
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Item, ItemActions, ItemContent, ItemDescription, ItemGroup, ItemMedia, ItemTitle } from '@/components/ui/item';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip';
import { useFormat, useMessages, validationMessage } from '@/lang';
import { createPasskey, getPasskey, type PasskeyAnswer, passkeysSupported } from '@/passkey';

interface Passkey {
    id: number;
    created: string;
    used: string | null;
    backedUp: boolean;
}

interface Props {
    passkeys: Passkey[];
    confirm: { publicKey: PublicKeyCredentialRequestOptionsJSON } | null;
    add: { publicKey: PublicKeyCredentialCreationOptionsJSON };
}

/**
 * The user's own passkeys. Adding or removing one asks for a fresh sign-in with a passkey the user
 * holds first (ASVS 5.0 7.5.1); the server checks both answers in one request.
 */
export default function Passkeys({ passkeys, confirm, add }: Props) {
    const t = useMessages();
    const m = t.myAccount;
    const { date } = useFormat();
    const page = usePage<{ errors: Record<string, string> }>();
    const { errors } = page.props;
    const changed = page.flash.changed === true;
    const [cancelled, setCancelled] = useState(false);
    const [busy, setBusy] = useState(false);
    const href = '/account/passkeys';
    const supported = passkeysSupported() && confirm !== null;
    const message = !supported
        ? t.passkey.unsupported
        : cancelled
          ? m.cancelled
          : errors.credential
            ? validationMessage(t, errors.credential)
            : null;

    /** Runs the ceremonies, then sends their answers; a cancelled prompt changes nothing. */
    async function change(ceremonies: () => Promise<PasskeyAnswer>, send: (payload: PasskeyAnswer) => void) {
        setBusy(true);
        setCancelled(false);
        try {
            send(await ceremonies());
        } catch {
            setCancelled(true);
            setBusy(false);
        }
    }

    /** Signs in afresh first; a user without a passkey has nothing to sign in with. */
    const confirmed = (ceremony: (confirmation: PasskeyAnswer) => Promise<PasskeyAnswer>) => async () => {
        if (confirm === null) {
            throw new Error('no passkey to sign in afresh with');
        }

        return ceremony(await getPasskey(confirm));
    };

    const addPasskey = () =>
        change(
            confirmed(async (confirmation) => ({ confirmation, credential: await createPasskey(add) })),
            (payload) => router.post(href, payload, { preserveScroll: true, onFinish: () => setBusy(false) }),
        );

    const removePasskey = (id: number) =>
        change(
            confirmed(async (confirmation) => ({ confirmation })),
            (data) => router.delete(`${href}/${id}`, { data, preserveScroll: true, onFinish: () => setBusy(false) }),
        );

    return (
        <SettingsLayout
            title={t.settings.myAccount.title}
            sections={[{ href, label: t.settings.myAccount.sections.passkeys }]}
            current={href}
            action={
                <Button onClick={addPasskey} disabled={busy || !supported}>
                    <PlusIcon data-icon="inline-start" />
                    {m.addPasskey}
                </Button>
            }
        >
            <div aria-live="polite">
                {message && (
                    <Alert variant="destructive">
                        <AlertDescription>{message}</AlertDescription>
                    </Alert>
                )}
                {changed && (
                    <Alert>
                        <AlertDescription className="flex flex-wrap items-center justify-between gap-2">
                            {m.endOthersLine}
                            <Button
                                variant="outline"
                                size="sm"
                                onClick={() => router.delete('/sessions/others', { preserveScroll: true })}
                            >
                                {m.endOthers}
                            </Button>
                        </AlertDescription>
                    </Alert>
                )}
            </div>
            <ItemGroup className="gap-2" aria-label={m.passkeysCaption}>
                {passkeys.map((passkey) => (
                    <Item key={passkey.id} variant="outline">
                        <ItemMedia variant="icon">{passkey.backedUp ? <CloudIcon /> : <KeyRoundIcon />}</ItemMedia>
                        <ItemContent>
                            <ItemTitle>
                                {m.passkeyName}
                                <Tooltip>
                                    <TooltipTrigger
                                        render={<Badge variant="outline" className="font-normal" tabIndex={0} />}
                                    >
                                        <InfoIcon />
                                        {passkey.backedUp ? m.backedUp : m.notBackedUp}
                                    </TooltipTrigger>
                                    <TooltipContent>{m.backupWhy}</TooltipContent>
                                </Tooltip>
                            </ItemTitle>
                            <ItemDescription>
                                {m.created(date(passkey.created))} ·{' '}
                                {passkey.used ? m.used(date(passkey.used)) : m.unused}
                            </ItemDescription>
                        </ItemContent>
                        <ItemActions>
                            <RowActions
                                name={`${m.passkeyName} ${date(passkey.created)}`}
                                actions={[
                                    {
                                        label: t.common.remove,
                                        icon: Trash2Icon,
                                        destructive: true,
                                        disabled: busy || !supported,
                                        dialog: (dialog) => (
                                            <RemoveDialog {...dialog} onRemove={() => removePasskey(passkey.id)} />
                                        ),
                                    },
                                ]}
                            />
                        </ItemActions>
                    </Item>
                ))}
            </ItemGroup>
        </SettingsLayout>
    );
}

function RemoveDialog({ open, onOpenChange, finalFocus, onRemove }: RowDialog & { onRemove: () => void }) {
    const t = useMessages();
    const m = t.myAccount;

    return (
        <AlertDialog open={open} onOpenChange={onOpenChange}>
            <AlertDialogContent finalFocus={finalFocus}>
                <AlertDialogHeader>
                    <AlertDialogTitle>{m.removeTitle}</AlertDialogTitle>
                    <AlertDialogDescription>{m.removeLine}</AlertDialogDescription>
                </AlertDialogHeader>
                <AlertDialogFooter>
                    <AlertDialogCancel>{t.common.cancel}</AlertDialogCancel>
                    <AlertDialogAction
                        variant="destructive"
                        onClick={() => {
                            onOpenChange(false);
                            onRemove();
                        }}
                    >
                        {t.common.remove}
                    </AlertDialogAction>
                </AlertDialogFooter>
            </AlertDialogContent>
        </AlertDialog>
    );
}
