// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, router, usePage } from '@inertiajs/react';
import {
    ArrowRightLeftIcon,
    CircleAlertIcon,
    InfoIcon,
    KeyRoundIcon,
    MailIcon,
    ShieldCheckIcon,
    Undo2Icon,
    UserCheckIcon,
    UserCogIcon,
    UserPlusIcon,
    UserStarIcon,
    UserXIcon,
    UsersIcon,
} from 'lucide-react';
import { useRef, useState } from 'react';

import { DatePicker } from '@/components/DatePicker';
import { FormDialog } from '@/components/form-dialog';
import { Hint } from '@/components/hint';
import { EmailAddress } from '@/components/email-address';
import { RowActions, rowActionsCell, type RowAction, type RowDialog } from '@/components/row-actions';
import { SettingsLayout } from '@/components/settings-layout';
import { useVerenigingSections } from '@/lib/settings-sections';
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
import { Button, buttonVariants } from '@/components/ui/button';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Switch } from '@/components/ui/switch';
import { Textarea } from '@/components/ui/textarea';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useFormat, useMessages, validationMessage } from '@/lang';
import type { Messages } from '@/lang/nl';
import { useForm } from '@/lib/form';

type Role = keyof Messages['leden']['roles'];

interface Person {
    id: number;
    name: string;
    email: string;
    role: Role;
    mayBook: boolean;
    appointedOn: string | null;
    proposedBy: number | null;
    /** Without a passkey yet, so the invitation is still open. */
    invited: boolean;
    /** Whether the signed-in user may send the open invitation again. */
    resend: boolean;
    /** Whether the user holds a passkey, which a reset revokes. */
    passkey: boolean;
    /** Who proposed to reset this penningmeester's passkeys, waiting for a second bestuurslid. */
    resetProposedBy: number | null;
    /** The new person's name when that proposal hands the account over. */
    handoverTo: string | null;
    /** Whether the server would let the signed-in user change or revoke this role. */
    canRevoke: boolean;
}

type Props = {
    people: Person[];
    /** The roles the signed-in user may invite into; `declaratieIndiener` is no role. */
    invites: Role[];
    me: number;
    can: { change: boolean; propose: boolean; book: boolean; configure: boolean };
    /** Every role needs a passkey that cannot be backed up. */
    hardwareKey: boolean;
    /** Whether the penningmeester skipped an item of Aan de slag, which this page shows again. */
    startSkipped: boolean;
    /** Whether the page links to the roles from Congressus groups. */
    congressus: boolean;
    /** Whether the user may invite a pasted list of addresses: only without an issuer. */
    list: boolean;
    /** Fewer than two people hold the penningmeester or a bestuur role. */
    tooFew: boolean;
    errors: Partial<Record<'role' | 'kind' | 'appointed_on', string>>;
};

/** The role each key of the UI sends; a declaratie-indiener has none. */
const kinds = {
    penningmeester: undefined,
    bestuur: 'bestuur',
    aspirant: 'aspirant_penningmeester',
    kascommissie: 'kascommissie',
    declaratieIndiener: undefined,
} as const satisfies Record<Role, string | undefined>;

/** The roles a penningmeester may change a role into; a penningmeester takes two bestuursleden. */
const changes = { bestuur: 'bestuur', kascommissie: 'kascommissie', aspirant: 'aspirant_penningmeester' } as const;

const users = '/settings/users';

// The settings section Gebruikers en rollen: every user with the role in force, and per row the
// actions the signed-in user may take.
export default function Users({
    people,
    invites,
    me,
    can,
    hardwareKey,
    startSkipped,
    congressus,
    list,
    tooFew,
    errors,
}: Props) {
    const t = useMessages();
    const sections = useVerenigingSections();
    const format = useFormat();
    const options = { preserveScroll: true };
    const invited = usePage().flash.invited as number | undefined;

    const actions = (person: Person): RowAction[] => {
        const list: RowAction[] = [];
        if (can.propose && (person.role === 'bestuur' || person.role === 'aspirant')) {
            if (person.proposedBy !== null && person.proposedBy !== me) {
                list.push({
                    label: t.leden.confirm,
                    icon: UserCheckIcon,
                    onSelect: () => router.post(`${users}/${person.id}/penningmeester`, {}, options),
                });
            } else if (person.proposedBy === null) {
                list.push({
                    label: t.leden.propose,
                    icon: UserStarIcon,
                    onSelect: () => router.post(`${users}/${person.id}/penningmeester-proposal`, {}, options),
                });
            }
        }
        if (person.resend) {
            list.push({
                label: t.leden.resend,
                icon: MailIcon,
                onSelect: () => router.post(`${users}/${person.id}/invitation`, {}, options),
            });
        }
        if (person.id === me && can.propose) {
            list.push({
                label: t.leden.ownHandover,
                icon: ArrowRightLeftIcon,
                onSelect: () => router.visit('/account/passkeys'),
            });
        } else if (person.role === 'penningmeester' && can.propose) {
            if (person.resetProposedBy === null) {
                list.push({
                    label: t.leden.proposeHandover,
                    icon: ArrowRightLeftIcon,
                    dialog: (dialog) => <Handover person={person} proposal {...dialog} />,
                });
                if (person.passkey) {
                    list.push({
                        label: t.leden.proposeReset,
                        icon: KeyRoundIcon,
                        destructive: true,
                        dialog: (dialog) => <Reset person={person} proposal {...dialog} />,
                    });
                }
            } else if (person.resetProposedBy !== me) {
                list.push({
                    label: person.handoverTo ? t.leden.confirmHandover(person.handoverTo) : t.leden.confirmReset,
                    icon: person.handoverTo ? ArrowRightLeftIcon : KeyRoundIcon,
                    destructive: true,
                    dialog: (dialog) => <Reset person={person} confirmation {...dialog} />,
                });
            } else {
                list.push({
                    label: t.leden.withdrawReset,
                    icon: Undo2Icon,
                    onSelect: () => router.delete(`${users}/${person.id}/passkey-reset`, options),
                });
            }
        } else if (person.role !== 'penningmeester' && person.role !== 'declaratieIndiener' && can.change) {
            list.push({
                label: t.leden.handover,
                icon: ArrowRightLeftIcon,
                dialog: (dialog) => <Handover person={person} {...dialog} />,
            });
            if (person.passkey) {
                list.push({
                    label: t.leden.reset,
                    icon: KeyRoundIcon,
                    destructive: true,
                    dialog: (dialog) => <Reset person={person} {...dialog} />,
                });
            }
        }
        if (person.role === 'declaratieIndiener' && !person.invited && can.change) {
            list.push({
                label: t.leden.giveRole,
                icon: UserCogIcon,
                dialog: (dialog) => <ChangeRole person={person} {...dialog} />,
            });
        }
        if (person.canRevoke) {
            list.push(
                {
                    label: t.leden.changeRole,
                    icon: UserCogIcon,
                    dialog: (dialog) => <ChangeRole person={person} {...dialog} />,
                },
                {
                    label: t.leden.revoke,
                    icon: UserXIcon,
                    destructive: true,
                    dialog: (dialog) => <Revoke person={person} {...dialog} />,
                },
            );
        }
        return list;
    };

    return (
        <SettingsLayout
            title={t.settings.vereniging.title}
            sections={sections}
            current={users}
            action={
                (invites.length > 0 || congressus || list) && (
                    <div className="flex flex-wrap gap-2">
                        {congressus && (
                            <Link href={`${users}/congressus-roles`} className={buttonVariants({ variant: 'outline' })}>
                                <ShieldCheckIcon data-icon="inline-start" />
                                {t.congressusRoles.button}
                            </Link>
                        )}
                        {list && <InviteList />}
                        {invites.length > 0 && <Invite invites={invites} />}
                    </div>
                )
            }
        >
            {tooFew && (
                <Alert>
                    <CircleAlertIcon />
                    <AlertDescription>{t.leden.tooFew}</AlertDescription>
                </Alert>
            )}
            {invited !== undefined && (
                <Alert>
                    <MailIcon />
                    <AlertDescription>{t.leden.listSent(invited)}</AlertDescription>
                </Alert>
            )}
            {errors.role && (
                <Alert variant="destructive">
                    <CircleAlertIcon />
                    <AlertDescription>{validationMessage(t, errors.role)}</AlertDescription>
                </Alert>
            )}
            <div className="flex items-center gap-3">
                <Switch
                    checked={hardwareKey}
                    onCheckedChange={(on) => router.put(`${users}/hardware-key`, { on }, options)}
                    disabled={!can.configure}
                    aria-labelledby="hardware-key"
                />
                <h3 id="hardware-key" className="font-medium">
                    {t.leden.hardwareKey}
                </h3>
                <Tooltip>
                    <TooltipTrigger
                        render={<Button variant="ghost" size="icon-sm" aria-label={t.leden.hardwareKeyWhy} />}
                    >
                        <InfoIcon />
                    </TooltipTrigger>
                    <TooltipContent>{t.leden.hardwareKeyWhy}</TooltipContent>
                </Tooltip>
            </div>
            {startSkipped && (
                <div className="flex items-center gap-3">
                    <h3 className="font-medium">{t.aanDeSlag.title}</h3>
                    <Button
                        variant="outline"
                        size="sm"
                        onClick={() => router.delete('/aan-de-slag/overgeslagen', options)}
                    >
                        {t.aanDeSlag.showAgain}
                    </Button>
                </div>
            )}
            <div className="overflow-hidden rounded-lg border">
                <Table>
                    <TableCaption className="sr-only">{t.leden.caption}</TableCaption>
                    <TableHeader className="bg-muted">
                        <TableRow>
                            <TableHead scope="col">{t.common.name}</TableHead>
                            <TableHead scope="col" className="hidden sm:table-cell">
                                {t.leden.role}
                            </TableHead>
                            <TableHead scope="col" className="whitespace-normal">
                                {t.leden.mayBook}
                            </TableHead>
                            <TableHead scope="col">
                                <span className="sr-only">{t.common.actions}</span>
                            </TableHead>
                        </TableRow>
                    </TableHeader>
                    <TableBody>
                        {people.map((person) => {
                            const rowActions = actions(person);
                            // On a phone the role stacks under the name, so the row fits without scrolling.
                            const role = (
                                <>
                                    <div className="flex flex-wrap items-center gap-1">
                                        <Badge variant={person.role === 'penningmeester' ? 'default' : 'secondary'}>
                                            {t.leden.roles[person.role]}
                                        </Badge>
                                        {person.proposedBy !== null && (
                                            <Badge variant="outline">{t.leden.proposed}</Badge>
                                        )}
                                        {person.resetProposedBy !== null && (
                                            <Badge variant="outline">
                                                {person.handoverTo
                                                    ? t.leden.handoverProposed(person.handoverTo)
                                                    : t.leden.resetProposed}
                                            </Badge>
                                        )}
                                        {person.invited && <Badge variant="outline">{t.leden.invited}</Badge>}
                                    </div>
                                    {person.appointedOn && (
                                        <div className="text-muted-foreground">{format.date(person.appointedOn)}</div>
                                    )}
                                </>
                            );
                            return (
                                <TableRow key={person.id}>
                                    <TableCell className="whitespace-normal wrap-break-word">
                                        <div className="font-medium">{person.name}</div>
                                        <div className="text-muted-foreground">
                                            <EmailAddress address={person.email} />
                                        </div>
                                        <div className="mt-1 sm:hidden">{role}</div>
                                    </TableCell>
                                    <TableCell className="hidden sm:table-cell">{role}</TableCell>
                                    <TableCell>
                                        {person.role === 'penningmeester' || person.role === 'bestuur' ? (
                                            <Switch
                                                checked={person.mayBook}
                                                disabled={person.role === 'penningmeester' || !can.book}
                                                aria-label={t.leden.mayBookFor(person.name)}
                                                onCheckedChange={(mayBook) =>
                                                    router.put(
                                                        `${users}/${person.id}/booking-right`,
                                                        { may_book: mayBook },
                                                        options,
                                                    )
                                                }
                                            />
                                        ) : (
                                            <span className="text-muted-foreground">—</span>
                                        )}
                                    </TableCell>
                                    <TableCell className={rowActionsCell}>
                                        {rowActions.length > 0 && (
                                            <RowActions name={person.name} actions={rowActions} />
                                        )}
                                    </TableCell>
                                </TableRow>
                            );
                        })}
                    </TableBody>
                </Table>
            </div>
        </SettingsLayout>
    );
}

// A pasted list or the text of a CSV file, one invitation without a role per address (#995). The
// server reads the list; the file never leaves the browser as a file.
function InviteList() {
    const t = useMessages();
    const [open, setOpen] = useState(false);
    const form = useForm({ addresses: '' });
    const error = form.errors.addresses && validationMessage(t, form.errors.addresses);

    return (
        <FormDialog
            open={open}
            onOpenChange={(opening) => {
                if (opening) {
                    form.reset();
                    form.clearErrors();
                }
                setOpen(opening);
            }}
            trigger={
                <Button variant="outline">
                    <UsersIcon data-icon="inline-start" />
                    {t.leden.inviteListButton}
                </Button>
            }
            title={t.leden.inviteList}
            submit={t.leden.inviteListSubmit}
            onSubmit={() => form.post(`${users}/list`, { preserveScroll: true, onSuccess: () => setOpen(false) })}
        >
            <Field data-invalid={error ? true : undefined}>
                <div className="flex items-center gap-1">
                    <FieldLabel htmlFor="invite-list">{t.leden.addresses}</FieldLabel>
                    <Hint text={t.leden.addressesHint} />
                </div>
                <Textarea
                    id="invite-list"
                    value={form.data.addresses}
                    onChange={(event) => form.setData('addresses', event.target.value)}
                    rows={8}
                    required
                    spellCheck={false}
                    placeholder={'piet@example.org\nAnna de Vries, anna@example.org'}
                    aria-invalid={error ? true : undefined}
                />
                <FieldError>{error}</FieldError>
            </Field>
            <Field>
                <FieldLabel htmlFor="invite-list-file">{t.leden.csvFile}</FieldLabel>
                <Input
                    id="invite-list-file"
                    type="file"
                    accept=".csv,.txt,text/csv,text/plain"
                    onChange={async (event) => {
                        const file = event.currentTarget.files?.[0];
                        if (file) form.setData('addresses', await file.text());
                    }}
                />
            </Field>
        </FormDialog>
    );
}

function Invite({ invites }: { invites: Role[] }) {
    const t = useMessages();
    const [open, setOpen] = useState(false);
    const fields = useRef<HTMLDivElement>(null);
    const form = useForm({ name: '', email: '', role: invites[0] });
    const items = invites.map((value) => ({ value, label: t.leden.roles[value] }));
    const error = (field: 'name' | 'email' | 'kind' | 'appointed_on') => {
        const key = (form.errors as Partial<Record<string, string>>)[field];
        return key && validationMessage(t, key);
    };

    return (
        <FormDialog
            open={open}
            onOpenChange={(opening) => {
                if (opening) {
                    form.reset();
                    form.clearErrors();
                }
                setOpen(opening);
            }}
            trigger={
                <Button>
                    <UserPlusIcon data-icon="inline-start" />
                    {t.leden.invite}
                </Button>
            }
            title={t.leden.inviteTitle}
            submit={t.leden.invite}
            onSubmit={() => {
                const date = fields.current?.querySelector<HTMLInputElement>('input[name="appointed_on"]')?.value;
                form.transform(({ name, email, role }) => ({
                    name,
                    email,
                    ...(kinds[role] && { kind: kinds[role] }),
                    ...(role === 'kascommissie' && { appointed_on: date ?? '' }),
                }));
                form.post(users, { preserveScroll: true, onSuccess: () => setOpen(false) });
            }}
        >
            <div ref={fields} className="contents">
                <Field data-invalid={form.errors.name ? true : undefined}>
                    <FieldLabel htmlFor="invite-name">{t.common.name}</FieldLabel>
                    <Input
                        id="invite-name"
                        value={form.data.name}
                        onChange={(event) => form.setData('name', event.target.value)}
                        maxLength={100}
                        required
                        aria-invalid={form.errors.name ? true : undefined}
                    />
                    <FieldError>{error('name')}</FieldError>
                </Field>
                <Field data-invalid={form.errors.email ? true : undefined}>
                    <FieldLabel htmlFor="invite-email">{t.common.email}</FieldLabel>
                    <Input
                        id="invite-email"
                        type="email"
                        value={form.data.email}
                        onChange={(event) => form.setData('email', event.target.value)}
                        maxLength={254}
                        required
                        aria-invalid={form.errors.email ? true : undefined}
                    />
                    <FieldError>{error('email')}</FieldError>
                </Field>
                <Field data-invalid={error('kind') ? true : undefined}>
                    <FieldLabel htmlFor="invite-role">{t.leden.role}</FieldLabel>
                    <Select
                        items={items}
                        value={form.data.role}
                        onValueChange={(value) => value && form.setData('role', value as Role)}
                    >
                        <SelectTrigger id="invite-role">
                            <SelectValue />
                        </SelectTrigger>
                        <SelectContent>
                            {items.map((item) => (
                                <SelectItem key={item.value} value={item.value}>
                                    {item.label}
                                </SelectItem>
                            ))}
                        </SelectContent>
                    </Select>
                    <FieldError>{error('kind')}</FieldError>
                </Field>
                {form.data.role === 'kascommissie' && (
                    <DatePicker name="appointed_on" label={t.leden.appointedOn} error={error('appointed_on')} />
                )}
            </div>
        </FormDialog>
    );
}

function ChangeRole({ person, open, onOpenChange, finalFocus }: { person: Person } & RowDialog) {
    const t = useMessages();
    const { errors } = usePage<Props>().props;
    const fields = useRef<HTMLDivElement>(null);
    const [kind, setKind] = useState<keyof typeof changes>(person.role === 'kascommissie' ? 'kascommissie' : 'bestuur');
    const items = (Object.keys(changes) as (keyof typeof changes)[]).map((value) => ({
        value,
        label: t.leden.roles[value],
    }));

    return (
        <FormDialog
            open={open}
            onOpenChange={onOpenChange}
            finalFocus={finalFocus}
            title={
                person.role === 'declaratieIndiener'
                    ? t.leden.giveRoleTitle(person.name)
                    : t.leden.changeRoleTitle(person.name)
            }
            submit={person.role === 'declaratieIndiener' ? t.leden.giveRole : t.leden.changeRole}
            onSubmit={() => {
                const date = fields.current?.querySelector<HTMLInputElement>('input[name="appointed_on"]')?.value;
                router.put(
                    `${users}/${person.id}/role`,
                    { kind: changes[kind], ...(kind === 'kascommissie' && { appointed_on: date ?? '' }) },
                    { preserveScroll: true, onSuccess: () => onOpenChange(false) },
                );
            }}
        >
            <div ref={fields} className="contents">
                <Field data-invalid={errors.kind ? true : undefined}>
                    <FieldLabel htmlFor="change-role">{t.leden.role}</FieldLabel>
                    <Select
                        items={items}
                        value={kind}
                        onValueChange={(value) => value && setKind(value as keyof typeof changes)}
                    >
                        <SelectTrigger id="change-role">
                            <SelectValue />
                        </SelectTrigger>
                        <SelectContent>
                            {items.map((item) => (
                                <SelectItem key={item.value} value={item.value}>
                                    {item.label}
                                </SelectItem>
                            ))}
                        </SelectContent>
                    </Select>
                    <FieldError>{errors.kind && validationMessage(t, errors.kind)}</FieldError>
                </Field>
                {kind === 'kascommissie' && (
                    <DatePicker
                        name="appointed_on"
                        label={t.leden.appointedOn}
                        defaultValue={person.appointedOn ?? undefined}
                        error={errors.appointed_on && validationMessage(t, errors.appointed_on)}
                    />
                )}
            </div>
        </FormDialog>
    );
}

function Revoke({ person, open, onOpenChange, finalFocus }: { person: Person } & RowDialog) {
    const t = useMessages();

    return (
        <AlertDialog open={open} onOpenChange={onOpenChange}>
            <AlertDialogContent finalFocus={finalFocus}>
                <AlertDialogHeader>
                    <AlertDialogTitle>{t.leden.revokeTitle(person.name)}</AlertDialogTitle>
                    <AlertDialogDescription>{t.leden.revokeLine}</AlertDialogDescription>
                </AlertDialogHeader>
                <AlertDialogFooter>
                    <AlertDialogCancel>{t.common.cancel}</AlertDialogCancel>
                    <AlertDialogAction
                        variant="destructive"
                        onClick={() =>
                            router.delete(`${users}/${person.id}/role`, {
                                preserveScroll: true,
                                onFinish: () => onOpenChange(false),
                            })
                        }
                    >
                        {t.leden.revoke}
                    </AlertDialogAction>
                </AlertDialogFooter>
            </AlertDialogContent>
        </AlertDialog>
    );
}

function Reset({
    person,
    proposal = false,
    confirmation = false,
    open,
    onOpenChange,
    finalFocus,
}: { person: Person; proposal?: boolean; confirmation?: boolean } & RowDialog) {
    const t = useMessages();
    const label = confirmation ? t.leden.confirmReset : proposal ? t.leden.proposeReset : t.leden.reset;
    const finish = { preserveScroll: true, onFinish: () => onOpenChange(false) };

    return (
        <AlertDialog open={open} onOpenChange={onOpenChange}>
            <AlertDialogContent finalFocus={finalFocus}>
                <AlertDialogHeader>
                    <AlertDialogTitle>{t.leden.resetTitle(person.name)}</AlertDialogTitle>
                    <AlertDialogDescription>
                        {proposal ? t.leden.proposeResetLine : t.leden.resetLine}
                    </AlertDialogDescription>
                </AlertDialogHeader>
                <AlertDialogFooter>
                    <AlertDialogCancel>{t.common.cancel}</AlertDialogCancel>
                    <AlertDialogAction
                        variant="destructive"
                        onClick={() =>
                            confirmation
                                ? router.put(`${users}/${person.id}/passkey-reset`, {}, finish)
                                : router.post(`${users}/${person.id}/passkey-reset`, {}, finish)
                        }
                    >
                        {label}
                    </AlertDialogAction>
                </AlertDialogFooter>
            </AlertDialogContent>
        </AlertDialog>
    );
}

function Handover({
    person,
    proposal = false,
    open,
    onOpenChange,
    finalFocus,
}: { person: Person; proposal?: boolean } & RowDialog) {
    const t = useMessages();
    const form = useForm({ name: '' });
    const error = (form.errors as Partial<Record<string, string>>).name;

    return (
        <FormDialog
            open={open}
            onOpenChange={(opening) => {
                if (opening) {
                    form.reset();
                    form.clearErrors();
                }
                onOpenChange(opening);
            }}
            finalFocus={finalFocus}
            title={t.leden.handoverTitle(person.name)}
            line={proposal ? `${t.leden.handoverLine} ${t.leden.proposeHandoverLine}` : t.leden.handoverLine}
            submit={proposal ? t.leden.proposeHandover : t.leden.handover}
            disabled={form.processing}
            onSubmit={() =>
                form.post(`${users}/${person.id}/passkey-reset`, {
                    preserveScroll: true,
                    onSuccess: () => onOpenChange(false),
                })
            }
        >
            <Field data-invalid={error ? true : undefined}>
                <FieldLabel htmlFor={`handover-${person.id}`} className="flex items-center gap-1">
                    {t.leden.handoverName}
                    <Hint text={t.leden.handoverIssuer} />
                </FieldLabel>
                <Input
                    id={`handover-${person.id}`}
                    value={form.data.name}
                    onChange={(event) => form.setData('name', event.target.value)}
                    maxLength={200}
                    required
                    aria-invalid={error ? true : undefined}
                />
                <FieldError>{error && validationMessage(t, error)}</FieldError>
            </Field>
        </FormDialog>
    );
}
