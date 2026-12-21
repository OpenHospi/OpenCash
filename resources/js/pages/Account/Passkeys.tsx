// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, router, usePage } from '@inertiajs/react';
import { KeyRoundIcon, PencilIcon, PlusIcon, Trash2Icon } from 'lucide-react';
import { useState } from 'react';

import { AccountLayout } from '@/components/account-layout';
import { FormDialog } from '@/components/form-dialog';
import { OpenWorkBlock, type OpenWorkItem } from '@/components/open-work';
import { type Passkey, PasskeyList } from '@/components/passkey-list';
import { type RowDialog } from '@/components/row-actions';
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
import { Item, ItemActions, ItemContent, ItemDescription, ItemTitle } from '@/components/ui/item';
import { useMessages, validationMessage } from '@/lang';
import { type CreationOptions, createPasskey, getPasskey, type PasskeyAnswer, usePasskeysSupported } from '@/passkey';
import { useForm } from '@/lib/form';

interface Props {
    passkeys: Passkey[];
    confirm: { publicKey: PublicKeyCredentialRequestOptionsJSON } | null;
    /** For a user without a passkey who signs in through the issuer: whether they signed in there again. */
    issuer: { reauthenticated: boolean; handover: boolean } | null;
    /** Whether the user's account signs in through the vereniging's issuer too; null without an issuer. */
    issuerLink: 'open' | 'linked' | null;
    add: CreationOptions;
    /** The name proposed from the platform the browser reports. */
    proposedName: string;
    /** The vereniging requires a passkey that cannot be backed up, and the user has none yet. */
    hardwareKeyDue: boolean;
    /** A role holder signed in with one factor and no passkey, sent here from a page of the role. */
    roleNeedsPasskey: boolean;
    /** The user holds a bestuur role and may hand the own account over to a new person. */
    handover: boolean;
    /** What is still open in the books, shown when the user hands the account over. */
    openWork: OpenWorkItem[];
}

/**
 * The user's own passkeys. Adding or removing one asks for a fresh sign-in with a passkey the user
 * holds first (ASVS 5.0 7.5.1); the server checks both answers in one request. A user without a
 * passkey signs in again at the issuer before adding the first.
 */
export default function Passkeys({
    passkeys,
    confirm,
    issuer,
    issuerLink,
    add,
    proposedName,
    hardwareKeyDue,
    roleNeedsPasskey,
    handover,
    openWork,
}: Props) {
    const t = useMessages();
    const m = t.myAccount;
    const page = usePage<{ errors: Record<string, string> }>();
    const { errors } = page.props;
    const changed = page.flash.changed === true;
    const [cancelled, setCancelled] = useState(false);
    const [busy, setBusy] = useState(false);
    const href = '/account/passkeys';
    const browser = usePasskeysSupported();
    const supported = browser === true && (confirm !== null || issuer !== null);
    const message =
        browser === false || (browser === true && !supported)
            ? t.passkey.unsupported
            : cancelled
              ? m.cancelled
              : page.flash.issuer === 'other_account'
                ? t.signIn.issuer.other_account
                : page.flash.issuer !== undefined
                  ? t.signIn.issuer.refused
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

    /** Signs in afresh first; a user without a passkey signed in again at the issuer instead. */
    const confirmed = (ceremony: (confirmation: PasskeyAnswer | null) => Promise<PasskeyAnswer>) => async () =>
        ceremony(confirm === null ? null : await getPasskey(confirm));

    const addPasskey = (name: string) =>
        change(
            confirmed(async (confirmation) => ({
                ...(confirmation && { confirmation }),
                credential: await createPasskey(add),
                name,
            })),
            (payload) => router.post(href, payload, { preserveScroll: true, onFinish: () => setBusy(false) }),
        );

    const linkIssuer = () =>
        change(
            confirmed(async (confirmation) => ({ confirmation })),
            (data) => router.post('/account/issuer', data, { onFinish: () => setBusy(false) }),
        );

    const handOver = (name: string) =>
        change(
            confirmed(async (confirmation) => ({ ...(confirmation && { confirmation }), name })),
            (data) => router.post('/account/handover', data, { onFinish: () => setBusy(false) }),
        );

    const removePasskey = (id: number) =>
        change(
            confirmed(async (confirmation) => ({ confirmation })),
            (data) => router.delete(`${href}/${id}`, { data, preserveScroll: true, onFinish: () => setBusy(false) }),
        );

    return (
        <AccountLayout
            current="passkeys"
            action={
                <AddDialog
                    proposedName={proposedName}
                    disabled={busy || !supported}
                    issuer={issuer}
                    onAdd={addPasskey}
                />
            }
        >
            <div aria-live="polite">
                {roleNeedsPasskey && (
                    <Alert>
                        <KeyRoundIcon />
                        <AlertDescription className="flex flex-wrap items-center justify-between gap-2">
                            {m.roleNeedsPasskey}
                            <Link href="/declaraties" className="underline underline-offset-4">
                                {m.backToDeclaraties}
                            </Link>
                        </AlertDescription>
                    </Alert>
                )}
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
                {page.flash.issuerLinked === true && (
                    <Alert>
                        <AlertDescription>{m.issuerLinked}</AlertDescription>
                    </Alert>
                )}
                {changed && (
                    <Alert>
                        <AlertDescription className="flex flex-wrap items-center justify-between gap-2">
                            {m.endOthersLine}
                            <Button variant="outline" size="sm" render={<Link href="/account/sessies" />}>
                                {m.endOthers}
                            </Button>
                        </AlertDescription>
                    </Alert>
                )}
            </div>
            <PasskeyList
                passkeys={passkeys}
                actions={(passkey) => [
                    {
                        label: m.renamePasskey,
                        icon: PencilIcon,
                        dialog: (dialog) => <RenameDialog {...dialog} id={passkey.id} initial={passkey.name} />,
                    },
                    {
                        label: t.common.remove,
                        icon: Trash2Icon,
                        destructive: true,
                        disabled: busy || !supported,
                        dialog: (dialog) => <RemoveDialog {...dialog} onRemove={() => removePasskey(passkey.id)} />,
                    },
                ]}
            />
            {issuerLink && (
                <Item variant="outline">
                    <ItemContent>
                        <ItemTitle>{m.issuerLink}</ItemTitle>
                        {issuerLink === 'open' && <ItemDescription>{m.issuerLinkWhy}</ItemDescription>}
                    </ItemContent>
                    <ItemActions>
                        {issuerLink === 'linked' ? (
                            <Badge variant="secondary">{m.issuerLinked}</Badge>
                        ) : (
                            <Button variant="outline" size="sm" disabled={busy || !supported} onClick={linkIssuer}>
                                {m.issuerLinkButton}
                            </Button>
                        )}
                    </ItemActions>
                </Item>
            )}
            {handover && (confirm !== null || issuer !== null) && (
                <Item variant="outline">
                    <ItemContent>
                        <ItemTitle>{m.handover}</ItemTitle>
                        <ItemDescription>{m.handoverWhy}</ItemDescription>
                    </ItemContent>
                    <ItemActions>
                        <HandoverDialog
                            disabled={busy || !supported}
                            issuer={issuer}
                            openWork={openWork}
                            onHandOver={handOver}
                        />
                    </ItemActions>
                </Item>
            )}
        </AccountLayout>
    );
}

/**
 * Asks the name of a new passkey, proposed from the device, before the ceremonies start. A user who
 * must sign in again at the issuer goes there first, and the dialog opens again on the way back.
 */
function AddDialog({
    proposedName,
    disabled,
    issuer,
    onAdd,
}: {
    proposedName: string;
    disabled: boolean;
    issuer: Props['issuer'];
    onAdd: (name: string) => void;
}) {
    const t = useMessages();
    const m = t.myAccount;
    const [open, setOpen] = useState(issuer?.reauthenticated === true && !issuer.handover);
    const [name, setName] = useState(proposedName);

    if (issuer && !issuer.reauthenticated) {
        return (
            <FormDialog
                trigger={
                    <Button disabled={disabled}>
                        <PlusIcon data-icon="inline-start" />
                        {m.addPasskey}
                    </Button>
                }
                title={m.addPasskey}
                line={m.issuerFirst}
                submit={m.next}
                onSubmit={() => router.post('/account/passkeys/issuer')}
            />
        );
    }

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

/**
 * Asks the new person's name, then hands the own account over after a fresh sign-in. A user without
 * a passkey signs in again at the issuer first, and the dialog opens again on the way back.
 */
function HandoverDialog({
    disabled,
    issuer,
    openWork,
    onHandOver,
}: {
    disabled: boolean;
    issuer: Props['issuer'];
    openWork: OpenWorkItem[];
    onHandOver: (name: string) => void;
}) {
    const t = useMessages();
    const [open, setOpen] = useState(issuer?.reauthenticated === true && issuer.handover);
    const [name, setName] = useState('');

    if (issuer && !issuer.reauthenticated) {
        return (
            <FormDialog
                trigger={
                    <Button variant="outline" size="sm" disabled={disabled}>
                        {t.myAccount.handoverButton}
                    </Button>
                }
                title={t.myAccount.handover}
                line={t.myAccount.issuerFirst}
                submit={t.myAccount.next}
                onSubmit={() => router.post('/account/passkeys/issuer', { handover: true })}
            />
        );
    }

    return (
        <FormDialog
            open={open}
            onOpenChange={(opening) => {
                setName('');
                setOpen(opening);
            }}
            trigger={
                <Button variant="outline" size="sm" disabled={disabled}>
                    {t.myAccount.handoverButton}
                </Button>
            }
            title={t.myAccount.handover}
            line={t.leden.handoverLine}
            submit={t.myAccount.handoverButton}
            onSubmit={() => {
                setOpen(false);
                onHandOver(name.trim());
            }}
        >
            <OpenWorkBlock items={openWork} />
            <Field>
                <FieldLabel htmlFor="handover-name">{t.leden.handoverName}</FieldLabel>
                <Input
                    id="handover-name"
                    value={name}
                    onChange={(event) => setName(event.target.value)}
                    maxLength={200}
                    required
                />
            </Field>
        </FormDialog>
    );
}
