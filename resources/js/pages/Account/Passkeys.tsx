// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router, useForm, usePage } from '@inertiajs/react';
import { CloudIcon, InfoIcon, KeyRoundIcon, PencilIcon, PlusIcon, Trash2Icon } from 'lucide-react';
import { useState } from 'react';

import { FormDialog } from '@/components/form-dialog';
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
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Item, ItemActions, ItemContent, ItemDescription, ItemGroup, ItemMedia, ItemTitle } from '@/components/ui/item';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip';
import { useFormat, useMessages, validationMessage } from '@/lang';
import { type CreationOptions, createPasskey, getPasskey, type PasskeyAnswer, passkeysSupported } from '@/passkey';

interface Passkey {
    id: number;
    name: string;
    created: string;
    used: string | null;
    backedUp: boolean;
    /** The authenticator can never back it up (WebAuthn Level 3, 6.1, BE = 0). */
    deviceBound: boolean;
}

interface Props {
    passkeys: Passkey[];
    confirm: { publicKey: PublicKeyCredentialRequestOptionsJSON } | null;
    add: CreationOptions;
    /** The name proposed from the platform the browser reports. */
    proposedName: string;
    /** The vereniging requires a passkey that cannot be backed up, and the user has none yet. */
    hardwareKeyDue: boolean;
}

/**
 * The user's own passkeys. Adding or removing one asks for a fresh sign-in with a passkey the user
 * holds first (ASVS 5.0 7.5.1); the server checks both answers in one request.
 */
export default function Passkeys({ passkeys, confirm, add, proposedName, hardwareKeyDue }: Props) {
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
          : page.flash.hardwareKey === true
            ? validationMessage(t, 'hardwareKey')
            : errors.credential || errors.name
              ? validationMessage(t, errors.credential ?? errors.name)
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

    const addPasskey = (name: string) =>
        change(
            confirmed(async (confirmation) => ({ confirmation, credential: await createPasskey(add), name })),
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
            action={<AddDialog proposedName={proposedName} disabled={busy || !supported} onAdd={addPasskey} />}
        >
            <div aria-live="polite">
                {hardwareKeyDue && (
                    <Alert>
                        <KeyRoundIcon />
                        <AlertDescription>{m.hardwareKeyDue}</AlertDescription>
                    </Alert>
                )}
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
                        <ItemMedia variant="icon">{passkey.deviceBound ? <KeyRoundIcon /> : <CloudIcon />}</ItemMedia>
                        <ItemContent className="min-w-0">
                            <ItemTitle className="line-clamp-none max-w-full flex-wrap">
                                <span className="min-w-0 wrap-anywhere">{passkey.name}</span>
                                <Tooltip>
                                    <TooltipTrigger
                                        render={<Badge variant="outline" className="font-normal" tabIndex={0} />}
                                    >
                                        <InfoIcon />
                                        {passkey.deviceBound
                                            ? m.notBackedUp
                                            : passkey.backedUp
                                              ? m.backedUp
                                              : m.canBackUp}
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
                                name={passkey.name}
                                actions={[
                                    {
                                        label: m.renamePasskey,
                                        icon: PencilIcon,
                                        dialog: (dialog) => (
                                            <RenameDialog {...dialog} id={passkey.id} initial={passkey.name} />
                                        ),
                                    },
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

/** Asks the name of a new passkey, proposed from the device, before the ceremonies start. */
function AddDialog({
    proposedName,
    disabled,
    onAdd,
}: {
    proposedName: string;
    disabled: boolean;
    onAdd: (name: string) => void;
}) {
    const t = useMessages();
    const m = t.myAccount;
    const [open, setOpen] = useState(false);
    const [name, setName] = useState(proposedName);

    return (
        <FormDialog
            open={open}
            onOpenChange={(next) => {
                setOpen(next);
                if (next) {
                    setName(proposedName);
                }
            }}
            trigger={
                <Button disabled={disabled}>
                    <PlusIcon data-icon="inline-start" />
                    {m.addPasskey}
                </Button>
            }
            title={m.addPasskey}
            submit={m.next}
            onSubmit={() => {
                setOpen(false);
                onAdd(name.trim());
            }}
        >
            <Field>
                <FieldLabel htmlFor="new-passkey-name">{t.common.name}</FieldLabel>
                <Input
                    id="new-passkey-name"
                    value={name}
                    onChange={(event) => setName(event.target.value)}
                    maxLength={100}
                    required
                />
            </Field>
        </FormDialog>
    );
}

/** Gives a passkey another name; a name is a label, so it asks no fresh sign-in. */
function RenameDialog({ id, initial, ...dialog }: RowDialog & { id: number; initial: string }) {
    const t = useMessages();
    const form = useForm({ name: initial });
    const field = `passkey-${id}-name`;

    return (
        <FormDialog
            {...dialog}
            title={t.myAccount.renamePasskey}
            submit={t.common.save}
            onSubmit={() =>
                form.put(`/account/passkeys/${id}`, {
                    preserveScroll: true,
                    onSuccess: () => dialog.onOpenChange(false),
                })
            }
        >
            <Field data-invalid={form.errors.name ? true : undefined}>
                <FieldLabel htmlFor={field}>{t.common.name}</FieldLabel>
                <Input
                    id={field}
                    value={form.data.name}
                    onChange={(event) => form.setData('name', event.target.value)}
                    maxLength={100}
                    required
                    aria-invalid={form.errors.name ? true : undefined}
                />
                <FieldError>{form.errors.name && validationMessage(t, form.errors.name)}</FieldError>
            </Field>
        </FormDialog>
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
