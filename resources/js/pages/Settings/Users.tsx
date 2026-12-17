// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router, usePage } from '@inertiajs/react';
import { CircleAlertIcon, UserCheckIcon, UserCogIcon, UserStarIcon, UserXIcon } from 'lucide-react';
import { useRef, useState } from 'react';

import { DatePicker } from '@/components/DatePicker';
import { FormDialog } from '@/components/form-dialog';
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
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Switch } from '@/components/ui/switch';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useFormat, useMessages, validationMessage } from '@/lang';
import type { Messages } from '@/lang/nl';

type Role = keyof Messages['leden']['roles'];

interface Person {
    id: number;
    name: string;
    email: string;
    role: Role;
    mayBook: boolean;
    appointedOn: string | null;
    proposedBy: number | null;
}

type Props = {
    people: Person[];
    me: number;
    can: { change: boolean; propose: boolean; book: boolean };
    errors: Partial<Record<'role' | 'kind' | 'appointed_on', string>>;
};

/** The roles a penningmeester may change a role into; a penningmeester takes two bestuursleden. */
const changes = { bestuur: 'bestuur', kascommissie: 'kascommissie', aspirant: 'aspirant_penningmeester' } as const;

const users = '/settings/users';

// The settings section Gebruikers en rollen: every user with the role in force, and per row the
// actions the signed-in user may take.
export default function Users({ people, me, can, errors }: Props) {
    const t = useMessages();
    const sections = useVerenigingSections();
    const format = useFormat();
    const options = { preserveScroll: true };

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
        if (can.change && person.role !== 'declaratieIndiener') {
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
        <SettingsLayout title={t.settings.vereniging.title} sections={sections} current={users}>
            {errors.role && (
                <Alert variant="destructive">
                    <CircleAlertIcon />
                    <AlertDescription>{validationMessage(t, errors.role)}</AlertDescription>
                </Alert>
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
            title={t.leden.changeRoleTitle(person.name)}
            submit={t.leden.changeRole}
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
