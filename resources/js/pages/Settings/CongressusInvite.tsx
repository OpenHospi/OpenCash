// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router, usePage } from '@inertiajs/react';
import { CircleAlertIcon, CircleCheckIcon, UserPlusIcon } from 'lucide-react';
import { useState } from 'react';

import { SettingsLayout } from '@/components/settings-layout';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Field, FieldLabel } from '@/components/ui/field';
import {
    Select,
    SelectContent,
    SelectGroup,
    SelectItem,
    SelectLabel,
    SelectTrigger,
    SelectValue,
} from '@/components/ui/select';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useMessages, validationMessage } from '@/lang';
import { useVerenigingSections } from '@/lib/settings-sections';
import { useForm } from '@/lib/form';

interface Choice {
    id: number;
    name: string;
}

interface Member {
    id: number;
    name: string;
    email: string | null;
    /** Already a user of the vereniging. */
    known: boolean;
}

type Selection = { by: 'status' | 'filter'; id: number };

type Props = {
    statuses: Choice[];
    filters: Choice[];
    selection: Selection | null;
    members: Member[] | null;
    /** Congressus holds more members than the page lists. */
    more: boolean;
    /** Why Congressus gave no list, as a validation key. */
    error: string | null;
    errors: Partial<Record<'members', string>>;
};

const page = '/settings/users/congressus';

// Inviting members from the Congressus member list: pick a member status or a saved filter, tick
// the members, invite them in one go.
export default function CongressusInvite({ statuses, filters, selection, members, more, error, errors }: Props) {
    const t = useMessages();
    const sections = useVerenigingSections();
    const invited = usePage().flash.invited as { sent: number; skipped: number; waiting: number } | undefined;
    const open = (members ?? []).filter((member) => member.email !== null && !member.known);
    const [chosen, setChosen] = useState<Set<number>>(() => new Set(open.map((member) => member.id)));
    const form = useForm({});
    const value = selection ? `${selection.by}:${selection.id}` : null;
    const items = [
        ...statuses.map((status) => ({ value: `status:${status.id}`, label: status.name })),
        ...filters.map((filter) => ({ value: `filter:${filter.id}`, label: filter.name })),
    ];
    const toggle = (id: number, on: boolean) =>
        setChosen((current) => {
            const next = new Set(current);
            if (on) {
                next.add(id);
            } else {
                next.delete(id);
            }
            return next;
        });
    const all = open.length > 0 && open.every((member) => chosen.has(member.id));

    return (
        <SettingsLayout
            title={t.settings.vereniging.title}
            crumbs={[
                { href: '/settings/users', label: t.settings.vereniging.sections.gebruikers },
                { label: t.congressusInvite.title },
            ]}
            sections={sections}
            current="/settings/users"
        >
            <h2 className="text-lg font-semibold">{t.congressusInvite.title}</h2>
            {error && (
                <Alert variant="destructive">
                    <CircleAlertIcon />
                    <AlertDescription>{validationMessage(t, error)}</AlertDescription>
                </Alert>
            )}
            {errors.members && (
                <Alert variant="destructive">
                    <CircleAlertIcon />
                    <AlertDescription>{validationMessage(t, errors.members)}</AlertDescription>
                </Alert>
            )}
            {invited && (
                <Alert>
                    <CircleCheckIcon />
                    <AlertDescription>
                        {t.congressusInvite.result(invited.sent, invited.skipped, invited.waiting)}
                    </AlertDescription>
                </Alert>
            )}
            <Field className="max-w-sm">
                <FieldLabel htmlFor="congressus-selection">{t.congressusInvite.selection}</FieldLabel>
                <Select
                    items={items}
                    value={value}
                    onValueChange={(picked) => {
                        if (typeof picked !== 'string') {
                            return;
                        }
                        const [by, id] = picked.split(':');
                        router.get(page, { [by]: id });
                    }}
                >
                    <SelectTrigger id="congressus-selection">
                        <SelectValue placeholder={t.congressusInvite.pick} />
                    </SelectTrigger>
                    <SelectContent>
                        {statuses.length > 0 && (
                            <SelectGroup>
                                <SelectLabel>{t.congressusInvite.statuses}</SelectLabel>
                                {statuses.map((status) => (
                                    <SelectItem key={`status:${status.id}`} value={`status:${status.id}`}>
                                        {status.name}
                                    </SelectItem>
                                ))}
                            </SelectGroup>
                        )}
                        {filters.length > 0 && (
                            <SelectGroup>
                                <SelectLabel>{t.congressusInvite.filters}</SelectLabel>
                                {filters.map((filter) => (
                                    <SelectItem key={`filter:${filter.id}`} value={`filter:${filter.id}`}>
                                        {filter.name}
                                    </SelectItem>
                                ))}
                            </SelectGroup>
                        )}
                    </SelectContent>
                </Select>
            </Field>
            {members && selection && (
                <>
                    {more && (
                        <Alert>
                            <CircleAlertIcon />
                            <AlertDescription>{t.congressusInvite.more}</AlertDescription>
                        </Alert>
                    )}
                    <Table>
                        <TableCaption className="sr-only">{t.congressusInvite.title}</TableCaption>
                        <TableHeader>
                            <TableRow>
                                <TableHead className="w-10">
                                    <Checkbox
                                        aria-label={t.congressusInvite.all}
                                        checked={all}
                                        disabled={open.length === 0}
                                        onCheckedChange={(on) =>
                                            setChosen(new Set(on ? open.map((member) => member.id) : []))
                                        }
                                    />
                                </TableHead>
                                <TableHead>{t.common.name}</TableHead>
                                <TableHead>{t.common.email}</TableHead>
                            </TableRow>
                        </TableHeader>
                        <TableBody>
                            {members.length === 0 && (
                                <TableRow>
                                    <TableCell colSpan={3} className="text-muted-foreground">
                                        {t.congressusInvite.empty}
                                    </TableCell>
                                </TableRow>
                            )}
                            {members.map((member) => {
                                const invitable = member.email !== null && !member.known;
                                return (
                                    <TableRow key={member.id}>
                                        <TableCell>
                                            <Checkbox
                                                aria-label={member.name}
                                                checked={invitable && chosen.has(member.id)}
                                                disabled={!invitable}
                                                onCheckedChange={(on) => toggle(member.id, on)}
                                            />
                                        </TableCell>
                                        <TableCell className="font-medium">
                                            {member.name}
                                            {member.known && (
                                                <Badge variant="outline" className="ml-2">
                                                    {t.congressusInvite.known}
                                                </Badge>
                                            )}
                                        </TableCell>
                                        <TableCell className="text-muted-foreground">
                                            {member.email ?? t.congressusInvite.noEmail}
                                        </TableCell>
                                    </TableRow>
                                );
                            })}
                        </TableBody>
                    </Table>
                    <div>
                        <Button
                            disabled={chosen.size === 0 || form.processing}
                            onClick={() => {
                                form.transform(() => ({ [selection.by]: selection.id, members: [...chosen] }));
                                form.post(page, { preserveScroll: true });
                            }}
                        >
                            <UserPlusIcon data-icon="inline-start" />
                            {t.congressusInvite.invite(chosen.size)}
                        </Button>
                    </div>
                </>
            )}
        </SettingsLayout>
    );
}
