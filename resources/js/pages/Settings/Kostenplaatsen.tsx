// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router, useForm, usePage } from '@inertiajs/react';
import { HashIcon, LockIcon, PencilIcon, PlusIcon, Trash2Icon } from 'lucide-react';
import { useState } from 'react';

import { FormDialog } from '@/components/form-dialog';
import { RowActions, type RowDialog, rowActionsCell } from '@/components/row-actions';
import { SettingsLayout } from '@/components/settings-layout';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { InputGroup, InputGroupAddon, InputGroupInput } from '@/components/ui/input-group';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Switch } from '@/components/ui/switch';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip';
import { useMessages, validationMessage } from '@/lang';
import type { Messages } from '@/lang/nl';

interface Kostenplaats {
    id: number;
    /** Three digits, as "210". */
    number: string;
    name: string;
    /** Algemeen, the standard kostenplaats, which stays active. */
    fixed: boolean;
    active: boolean;
    commissie: boolean;
}

interface Subkostenplaats {
    id: number;
    kostenplaatsId: number;
    /** The number of its kostenplaats, as "210". */
    kostenplaats: string;
    /** Two digits, as "01". */
    number: string;
    name: string;
    active: boolean;
    /** Booking lines carry it, so it cannot be removed. */
    used: boolean;
}

interface Props {
    kostenplaatsen: Kostenplaats[];
    subkostenplaatsen: { on: boolean; list: Subkostenplaats[] };
    /** Whoever may book manages the subkostenplaatsen. */
    canBook: boolean;
    /** Only the penningmeester turns the layer on or off. */
    canConfigure: boolean;
    /** The kascommissie reads the books but not Gebruikers en rollen. */
    canViewUsers: boolean;
}

type Shown = keyof Messages['kostenplaatsen']['shown'];

const SETTINGS = '/settings/kostenplaatsen';

const visible = (shown: Shown, active: boolean) => shown === 'all' || (shown === 'active') === active;

/** The kostenplaatsen of the vereniging and their subkostenplaatsen (docs/ARCHITECTURE.md 4.5). */
export default function Kostenplaatsen({
    kostenplaatsen,
    subkostenplaatsen,
    canBook,
    canConfigure,
    canViewUsers,
}: Props) {
    const t = useMessages();
    const k = t.kostenplaatsen;
    const [shown, setShown] = useState<Shown>('all');
    const shownItems = (Object.keys(k.shown) as Shown[]).map((value) => ({ value, label: k.shown[value] }));

    return (
        <SettingsLayout
            title={t.settings.vereniging.title}
            sections={[
                ...(canViewUsers
                    ? [{ href: '/settings/users', label: t.settings.vereniging.sections.gebruikers }]
                    : []),
                { href: SETTINGS, label: t.settings.vereniging.sections.kostenplaatsen },
                ...(canViewUsers ? [{ href: '/settings/btw', label: t.settings.vereniging.sections.btw }] : []),
            ]}
            current={SETTINGS}
        >
            <div className="flex flex-col gap-8">
                <Field orientation="horizontal" className="w-auto">
                    <FieldLabel htmlFor="kostenplaatsen-shown" className="flex-none">
                        {k.show}
                    </FieldLabel>
                    <Select
                        items={shownItems}
                        value={shown}
                        onValueChange={(value: Shown | null) => value && setShown(value)}
                    >
                        <SelectTrigger id="kostenplaatsen-shown" className="w-40">
                            <SelectValue />
                        </SelectTrigger>
                        <SelectContent>
                            {shownItems.map((item) => (
                                <SelectItem key={item.value} value={item.value}>
                                    {item.label}
                                </SelectItem>
                            ))}
                        </SelectContent>
                    </Select>
                </Field>
                <div className="overflow-x-auto rounded-lg border">
                    <Table>
                        <TableCaption className="sr-only">{k.caption}</TableCaption>
                        <TableHeader className="bg-muted">
                            <TableRow>
                                <TableHead scope="col" className="w-20">
                                    {k.number}
                                </TableHead>
                                <TableHead scope="col">{t.common.name}</TableHead>
                            </TableRow>
                        </TableHeader>
                        <TableBody>
                            {kostenplaatsen
                                .filter((kostenplaats) => visible(shown, kostenplaats.active))
                                .map((kostenplaats) => (
                                    <TableRow key={kostenplaats.id}>
                                        <TableCell className="text-muted-foreground tabular-nums">
                                            {kostenplaats.number}
                                        </TableCell>
                                        <TableHead scope="row" className="font-normal">
                                            <span className="flex items-center gap-2">
                                                {kostenplaats.name}
                                                {kostenplaats.commissie && (
                                                    <Badge variant="secondary">{k.commissie}</Badge>
                                                )}
                                                {!kostenplaats.active && <Badge variant="outline">{k.inactive}</Badge>}
                                                {kostenplaats.fixed && (
                                                    <Tooltip>
                                                        <TooltipTrigger
                                                            render={
                                                                <Badge
                                                                    variant="outline"
                                                                    className="font-normal"
                                                                    tabIndex={0}
                                                                />
                                                            }
                                                        >
                                                            <LockIcon />
                                                            {k.fixed}
                                                        </TooltipTrigger>
                                                        <TooltipContent>{k.fixedWhy}</TooltipContent>
                                                    </Tooltip>
                                                )}
                                            </span>
                                        </TableHead>
                                    </TableRow>
                                ))}
                        </TableBody>
                    </Table>
                </div>
                <Subkostenplaatsen
                    {...subkostenplaatsen}
                    shown={shown}
                    canBook={canBook}
                    canConfigure={canConfigure}
                    kostenplaatsen={kostenplaatsen}
                />
            </div>
        </SettingsLayout>
    );
}

/** Turns the layer on and lists the subkostenplaatsen with their number under the kostenplaats. */
function Subkostenplaatsen({
    on,
    list,
    shown,
    canBook,
    canConfigure,
    kostenplaatsen,
}: Props['subkostenplaatsen'] & {
    shown: Shown;
    canBook: boolean;
    canConfigure: boolean;
    kostenplaatsen: Kostenplaats[];
}) {
    const t = useMessages();
    const a = t.subkostenplaatsen;
    const k = t.kostenplaatsen;
    const { errors } = usePage().props;
    const names = new Map(kostenplaatsen.map(({ number, name }) => [number, name]));

    return (
        <section aria-labelledby="subkostenplaatsen" className="flex flex-col gap-4">
            <div className="flex flex-wrap items-center gap-3">
                <Switch
                    checked={on}
                    onCheckedChange={(checked) =>
                        router.put('/settings/subkostenplaatsen', { on: checked }, { preserveScroll: true })
                    }
                    disabled={!canConfigure}
                    aria-labelledby="subkostenplaatsen"
                />
                <h3 id="subkostenplaatsen" className="font-medium">
                    {a.setting}
                </h3>
                {on && canBook && (
                    <AddSubkostenplaats kostenplaatsen={kostenplaatsen.filter((kostenplaats) => kostenplaats.active)} />
                )}
            </div>
            {errors.subkostenplaats && (
                <Alert variant="destructive">
                    <AlertDescription>{validationMessage(t, errors.subkostenplaats)}</AlertDescription>
                </Alert>
            )}
            {on && list.length > 0 && (
                <div className="overflow-x-auto rounded-lg border">
                    <Table>
                        <TableCaption className="sr-only">{a.list}</TableCaption>
                        <TableHeader className="bg-muted">
                            <TableRow>
                                <TableHead scope="col" className="w-28">
                                    {k.number}
                                </TableHead>
                                <TableHead scope="col">{a.label}</TableHead>
                                <TableHead scope="col">{t.common.kostenplaats}</TableHead>
                                {canBook && (
                                    <TableHead scope="col" className="w-12">
                                        <span className="sr-only">{t.common.actions}</span>
                                    </TableHead>
                                )}
                            </TableRow>
                        </TableHeader>
                        <TableBody>
                            {list
                                .filter((sub) => visible(shown, sub.active))
                                .map((sub) => (
                                    <TableRow key={sub.id}>
                                        <TableCell>
                                            <span className="text-muted-foreground tabular-nums">
                                                {sub.kostenplaats}.{sub.number}
                                            </span>
                                        </TableCell>
                                        <TableHead scope="row" className="font-normal whitespace-normal">
                                            <span className="flex flex-wrap items-center gap-2">
                                                {sub.name}
                                                {!sub.active && <Badge variant="outline">{k.inactive}</Badge>}
                                            </span>
                                        </TableHead>
                                        <TableCell>
                                            <span className="text-muted-foreground tabular-nums">
                                                {sub.kostenplaats}
                                            </span>{' '}
                                            {names.get(sub.kostenplaats)}
                                        </TableCell>
                                        {canBook && (
                                            <TableCell className={rowActionsCell}>
                                                <SubkostenplaatsActions sub={sub} />
                                            </TableCell>
                                        )}
                                    </TableRow>
                                ))}
                        </TableBody>
                    </Table>
                </div>
            )}
        </section>
    );
}

/** The ⋯ menu of a subkostenplaats: rename, renumber, switch on or off, and remove while unused. */
function SubkostenplaatsActions({ sub }: { sub: Subkostenplaats }) {
    const t = useMessages();
    const k = t.kostenplaatsen;
    const path = `/subkostenplaatsen/${sub.id}`;

    return (
        <RowActions
            name={sub.name}
            actions={[
                {
                    label: t.common.rename,
                    icon: PencilIcon,
                    dialog: (dialog) => (
                        <ChangeDialog
                            {...dialog}
                            path={path}
                            field="name"
                            initial={sub.name}
                            title={t.subkostenplaatsen.renameTitle}
                        />
                    ),
                },
                {
                    label: k.renumber,
                    icon: HashIcon,
                    dialog: (dialog) => (
                        <ChangeDialog
                            {...dialog}
                            path={path}
                            field="number"
                            initial={sub.number}
                            prefix={`${sub.kostenplaats}.`}
                            title={k.renumberOf(sub.name)}
                        />
                    ),
                },
                {
                    label: k.active,
                    checked: sub.active,
                    onCheckedChange: (active) => router.patch(path, { active }, { preserveScroll: true }),
                },
                {
                    label: t.common.remove,
                    icon: Trash2Icon,
                    destructive: true,
                    disabled: sub.used,
                    hint: sub.used ? t.subkostenplaatsen.inUse : undefined,
                    onSelect: () => router.delete(path, { preserveScroll: true }),
                },
            ]}
        />
    );
}

/** Changes the name or the two-digit number of a subkostenplaats in a dialog. */
function ChangeDialog({
    path,
    field,
    initial,
    prefix,
    title,
    ...dialog
}: RowDialog & { path: string; field: 'name' | 'number'; initial: string; prefix?: string; title: string }) {
    const t = useMessages();
    const form = useForm({ [field]: initial });
    const id = `${path.replaceAll('/', '-')}-${field}`;
    const error = form.errors[field];

    return (
        <FormDialog
            {...dialog}
            title={title}
            submit={t.common.save}
            onSubmit={() => form.patch(path, { preserveScroll: true, onSuccess: () => dialog.onOpenChange(false) })}
        >
            <Field data-invalid={error ? true : undefined}>
                <FieldLabel htmlFor={id}>{field === 'name' ? t.common.name : t.kostenplaatsen.number}</FieldLabel>
                {field === 'name' ? (
                    <Input
                        id={id}
                        value={form.data[field]}
                        onChange={(event) => form.setData(field, event.target.value)}
                        maxLength={100}
                        required
                        aria-invalid={error ? true : undefined}
                    />
                ) : (
                    <InputGroup className="w-28">
                        <InputGroupAddon className="pr-0 tabular-nums">{prefix}</InputGroupAddon>
                        <InputGroupInput
                            id={id}
                            value={form.data[field]}
                            onChange={(event) => form.setData(field, event.target.value)}
                            inputMode="numeric"
                            maxLength={2}
                            pattern="[0-9]{1,2}"
                            required
                            aria-invalid={error ? true : undefined}
                            className="tabular-nums"
                        />
                    </InputGroup>
                )}
                <FieldError>{error && validationMessage(t, error)}</FieldError>
            </Field>
        </FormDialog>
    );
}

/** Adds a subkostenplaats by name under an active kostenplaats; it gets the next free number there. */
function AddSubkostenplaats({ kostenplaatsen }: { kostenplaatsen: Kostenplaats[] }) {
    const t = useMessages();
    const [open, setOpen] = useState(false);
    const items = kostenplaatsen.map(({ id, number, name }) => ({ value: String(id), label: `${number} ${name}` }));
    const form = useForm({ kostenplaats_id: items[0]?.value ?? '', name: '' });

    return (
        <FormDialog
            open={open}
            onOpenChange={setOpen}
            trigger={
                <Button variant="outline" size="sm" className="ml-auto">
                    <PlusIcon data-icon="inline-start" />
                    {t.subkostenplaatsen.add}
                </Button>
            }
            title={t.subkostenplaatsen.add}
            submit={t.common.save}
            onSubmit={() =>
                form.post('/subkostenplaatsen', {
                    preserveScroll: true,
                    onSuccess: () => {
                        form.reset('name');
                        setOpen(false);
                    },
                })
            }
        >
            <Field data-invalid={form.errors.kostenplaats_id ? true : undefined}>
                <FieldLabel htmlFor="subkostenplaats-kostenplaats">{t.common.kostenplaats}</FieldLabel>
                <Select
                    items={items}
                    value={form.data.kostenplaats_id}
                    onValueChange={(value: string | null) => value && form.setData('kostenplaats_id', value)}
                >
                    <SelectTrigger id="subkostenplaats-kostenplaats" className="w-full">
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
                <FieldError>
                    {form.errors.kostenplaats_id && validationMessage(t, form.errors.kostenplaats_id)}
                </FieldError>
            </Field>
            <Field data-invalid={form.errors.name ? true : undefined}>
                <FieldLabel htmlFor="new-subkostenplaats">{t.common.name}</FieldLabel>
                <Input
                    id="new-subkostenplaats"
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
