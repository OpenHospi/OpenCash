// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router, usePage } from '@inertiajs/react';
import {
    HashIcon,
    LandmarkIcon,
    LockIcon,
    PencilIcon,
    PlusIcon,
    PowerIcon,
    PowerOffIcon,
    Trash2Icon,
    UserRoundMinusIcon,
    UsersRoundIcon,
} from 'lucide-react';
import { useState } from 'react';

import { FormDialog } from '@/components/form-dialog';
import { NumberedSelect } from '@/components/numbered-select';
import { RowActions, type RowDialog, rowActionsCell } from '@/components/row-actions';
import { SettingsLayout } from '@/components/settings-layout';
import { useVerenigingSections } from '@/lib/settings-sections';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Field, FieldError, FieldGroup, FieldLabel, FieldLegend, FieldSet } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { InputGroup, InputGroupAddon, InputGroupInput } from '@/components/ui/input-group';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Switch } from '@/components/ui/switch';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip';
import { useMessages, validationMessage } from '@/lang';
import type { Messages } from '@/lang/nl';
import { useForm } from '@/lib/form';

interface Kostenplaats {
    id: number;
    /** Three digits, as "210". */
    number: string;
    name: string;
    /** Algemeen, the standard kostenplaats, which stays active. */
    fixed: boolean;
    active: boolean;
    commissie: boolean;
    /** Booking lines use it, so it cannot be removed. */
    used: boolean;
    /** Its own kas and bank accounts. */
    accounts: MoneyAccount[];
}

/** A kas or bank account of the vereniging, and the kostenplaats it is the own account of. */
interface MoneyAccount {
    id: number;
    number: string;
    name: string;
    kostenplaatsId: number | null;
}

/** A range of a hundred numbers: `from` is its first number, `next` the number a new kostenplaats in it gets. */
interface Group {
    from: string;
    name: string | null;
    next: string | null;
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
    groups: Group[];
    /** The number a new kostenplaats gets outside a group: the next ten after the highest. */
    next: string | null;
    subkostenplaatsen: { on: boolean; list: Subkostenplaats[] };
    /** Whoever may book manages the subkostenplaatsen. */
    canBook: boolean;
    /** Only the penningmeester manages the kostenplaatsen, names the groups and turns the layer on or off. */
    canConfigure: boolean;
    /** The kas and bank accounts a kostenplaats may own. */
    moneyAccounts: MoneyAccount[];
    /** The kascommissie reads the books but not Gebruikers en rollen. */
    canViewUsers: boolean;
}

type Shown = keyof Messages['kostenplaatsen']['shown'];

const SETTINGS = '/settings/kostenplaatsen';

const visible = (shown: Shown, active: boolean) => shown === 'all' || (shown === 'active') === active;

/** The kostenplaatsen of the vereniging and their subkostenplaatsen (docs/ARCHITECTURE.md 4.5). */
export default function Kostenplaatsen({
    kostenplaatsen,
    groups,
    next,
    subkostenplaatsen,
    canBook,
    canConfigure,
    canViewUsers,
    moneyAccounts,
}: Props) {
    const t = useMessages();
    const k = t.kostenplaatsen;
    const { errors } = usePage().props;
    const sections = useVerenigingSections(canViewUsers);
    const [shown, setShown] = useState<Shown>('all');
    const shownItems = (Object.keys(k.shown) as Shown[]).map((value) => ({ value, label: k.shown[value] }));

    return (
        <SettingsLayout
            title={t.settings.vereniging.title}
            sections={sections}
            current={SETTINGS}
            action={canConfigure && <AddKostenplaats groups={groups} next={next} />}
        >
            <div className="flex flex-col gap-8">
                {(errors.kostenplaats || errors.active) && (
                    <Alert variant="destructive">
                        <AlertDescription>
                            {validationMessage(t, errors.kostenplaats ?? errors.active ?? '')}
                        </AlertDescription>
                    </Alert>
                )}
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
                                {canConfigure && (
                                    <TableHead scope="col" className="w-12">
                                        <span className="sr-only">{t.common.actions}</span>
                                    </TableHead>
                                )}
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
                                        <TableHead scope="row" className="font-normal whitespace-normal">
                                            <span className="flex flex-wrap items-center gap-2">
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
                                                {kostenplaats.accounts.map((account) => (
                                                    <Badge key={account.id} variant="outline" className="font-normal">
                                                        <LandmarkIcon />
                                                        <span className="tabular-nums">{account.number}</span>{' '}
                                                        {account.name}
                                                    </Badge>
                                                ))}
                                            </span>
                                        </TableHead>
                                        {canConfigure && (
                                            <TableCell className={rowActionsCell}>
                                                <KostenplaatsActions
                                                    kostenplaats={kostenplaats}
                                                    moneyAccounts={moneyAccounts}
                                                />
                                            </TableCell>
                                        )}
                                    </TableRow>
                                ))}
                        </TableBody>
                    </Table>
                </div>
                <Groups groups={groups} canConfigure={canConfigure} />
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

/**
 * The ⋯ menu of a kostenplaats: rename, renumber, its own accounts, commissie, switch on or off, and
 * remove while unused.
 */
function KostenplaatsActions({
    kostenplaats,
    moneyAccounts,
}: {
    kostenplaats: Kostenplaats;
    moneyAccounts: MoneyAccount[];
}) {
    const t = useMessages();
    const k = t.kostenplaatsen;
    const path = `/kostenplaatsen/${kostenplaats.id}`;

    return (
        <RowActions
            name={kostenplaats.name}
            actions={[
                {
                    label: t.common.rename,
                    icon: PencilIcon,
                    dialog: (dialog) => (
                        <ChangeDialog
                            {...dialog}
                            path={path}
                            field="name"
                            initial={kostenplaats.name}
                            title={k.renameTitle}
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
                            initial={kostenplaats.number}
                            digits={3}
                            title={k.renumberOf(kostenplaats.name)}
                        />
                    ),
                },
                {
                    label: k.ownAccounts,
                    icon: LandmarkIcon,
                    dialog: (dialog) => (
                        <OwnAccountsDialog
                            {...dialog}
                            kostenplaats={kostenplaats}
                            choices={moneyAccounts.filter(
                                (account) =>
                                    account.kostenplaatsId === null || account.kostenplaatsId === kostenplaats.id,
                            )}
                        />
                    ),
                },
                {
                    label: kostenplaats.commissie ? k.unmarkCommissie : k.markCommissie,
                    icon: kostenplaats.commissie ? UserRoundMinusIcon : UsersRoundIcon,
                    onSelect: () =>
                        router.patch(path, { commissie: !kostenplaats.commissie }, { preserveScroll: true }),
                },
                {
                    label: kostenplaats.active ? k.deactivate : k.activate,
                    icon: kostenplaats.active ? PowerOffIcon : PowerIcon,
                    disabled: kostenplaats.fixed,
                    onSelect: () => router.patch(path, { active: !kostenplaats.active }, { preserveScroll: true }),
                },
                {
                    label: t.common.remove,
                    icon: Trash2Icon,
                    destructive: true,
                    disabled: kostenplaats.fixed || kostenplaats.used,
                    hint: kostenplaats.used ? k.inUse : undefined,
                    onSelect: () => router.delete(path, { preserveScroll: true }),
                },
            ]}
        />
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
                            digits={2}
                            prefix={`${sub.kostenplaats}.`}
                            title={k.renumberOf(sub.name)}
                        />
                    ),
                },
                {
                    label: sub.active ? k.deactivate : k.activate,
                    icon: sub.active ? PowerOffIcon : PowerIcon,
                    onSelect: () => router.patch(path, { active: !sub.active }, { preserveScroll: true }),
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

/** Picks the kas and bank accounts of a kostenplaats among those no other kostenplaats owns. */
function OwnAccountsDialog({
    kostenplaats,
    choices,
    ...dialog
}: RowDialog & { kostenplaats: Kostenplaats; choices: MoneyAccount[] }) {
    const t = useMessages();
    const k = t.kostenplaatsen;
    const form = useForm({ accounts: kostenplaats.accounts.map((account) => account.id) });
    const error = form.errors.accounts;

    return (
        <FormDialog
            {...dialog}
            title={k.ownAccountsOf(kostenplaats.name)}
            submit={t.common.save}
            onSubmit={() =>
                form.put(`/kostenplaatsen/${kostenplaats.id}/rekeningen`, {
                    preserveScroll: true,
                    onSuccess: () => dialog.onOpenChange(false),
                })
            }
        >
            {choices.length === 0 ? (
                <p className="text-muted-foreground text-sm">{k.noMoneyAccounts}</p>
            ) : (
                <FieldSet data-invalid={error ? true : undefined}>
                    <FieldLegend variant="label" className="sr-only">
                        {k.ownAccounts}
                    </FieldLegend>
                    <FieldGroup className="gap-3">
                        {choices.map((account) => {
                            const id = `own-account-${kostenplaats.id}-${account.id}`;
                            return (
                                <Field key={account.id} orientation="horizontal">
                                    <Checkbox
                                        id={id}
                                        checked={form.data.accounts.includes(account.id)}
                                        onCheckedChange={(checked) =>
                                            form.setData(
                                                'accounts',
                                                checked === true
                                                    ? [...form.data.accounts, account.id]
                                                    : form.data.accounts.filter((linked) => linked !== account.id),
                                            )
                                        }
                                        aria-invalid={error ? true : undefined}
                                    />
                                    <FieldLabel htmlFor={id} className="font-normal">
                                        <span className="text-muted-foreground tabular-nums">{account.number}</span>{' '}
                                        {account.name}
                                    </FieldLabel>
                                </Field>
                            );
                        })}
                    </FieldGroup>
                    <FieldError>{error && validationMessage(t, error)}</FieldError>
                </FieldSet>
            )}
        </FormDialog>
    );
}

/** Changes the name or the number of a kostenplaats or subkostenplaats in a dialog. */
function ChangeDialog({
    path,
    field,
    initial,
    digits = 2,
    prefix,
    title,
    ...dialog
}: RowDialog & {
    path: string;
    field: 'name' | 'number';
    initial: string;
    digits?: number;
    prefix?: string;
    title: string;
}) {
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
                        {prefix && <InputGroupAddon className="pr-0 tabular-nums">{prefix}</InputGroupAddon>}
                        <InputGroupInput
                            id={id}
                            value={form.data[field]}
                            onChange={(event) => form.setData(field, event.target.value)}
                            inputMode="numeric"
                            maxLength={digits}
                            pattern={`[0-9]{1,${digits}}`}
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
    const items = kostenplaatsen.map(({ id, number, name }) => ({ value: String(id), number, name }));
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
            <NumberedSelect
                id="subkostenplaats-kostenplaats"
                name="kostenplaats_id"
                label={t.common.kostenplaats}
                items={items}
                defaultValue={form.data.kostenplaats_id}
                onValue={(value) => form.setData('kostenplaats_id', value)}
            />
            {form.errors.kostenplaats_id && (
                <FieldError>{validationMessage(t, form.errors.kostenplaats_id)}</FieldError>
            )}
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

/** Adds a kostenplaats with the next free number of the chosen group, which the user may change. */
function AddKostenplaats({ groups, next }: { groups: Group[]; next: string | null }) {
    const t = useMessages();
    const k = t.kostenplaatsen;
    const [open, setOpen] = useState(false);
    const named = groups.filter((group) => group.name !== null && group.next !== null);
    const items = named.map((group) => ({ value: group.from, label: `${group.from} ${group.name}` }));
    const [group, setGroup] = useState('');
    const form = useForm({ name: '', number: '' });

    return (
        <FormDialog
            open={open}
            onOpenChange={(opening) => {
                // The groups and the numbers they propose change after each save, so each opening
                // starts from the current ones.
                if (opening) {
                    const first = named[0];
                    setGroup(first?.from ?? '');
                    form.setData({ name: '', number: first?.next ?? next ?? '' });
                    form.clearErrors();
                }
                setOpen(opening);
            }}
            trigger={
                <Button>
                    <PlusIcon data-icon="inline-start" />
                    {k.add}
                </Button>
            }
            title={k.add}
            submit={t.common.save}
            onSubmit={() =>
                form.post('/kostenplaatsen', {
                    preserveScroll: true,
                    onSuccess: () => setOpen(false),
                })
            }
        >
            <Field data-invalid={form.errors.name ? true : undefined}>
                <FieldLabel htmlFor="new-kostenplaats">{t.common.name}</FieldLabel>
                <Input
                    id="new-kostenplaats"
                    value={form.data.name}
                    onChange={(event) => form.setData('name', event.target.value)}
                    maxLength={100}
                    required
                    aria-invalid={form.errors.name ? true : undefined}
                />
                <FieldError>{form.errors.name && validationMessage(t, form.errors.name)}</FieldError>
            </Field>
            {items.length > 0 && (
                <Field>
                    <FieldLabel htmlFor="new-kostenplaats-group">{k.group}</FieldLabel>
                    <Select
                        items={items}
                        value={group}
                        onValueChange={(value: string | null) => {
                            if (value === null) return;
                            setGroup(value);
                            form.setData('number', named.find((item) => item.from === value)?.next ?? '');
                        }}
                    >
                        <SelectTrigger id="new-kostenplaats-group" className="w-full">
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
                </Field>
            )}
            <Field data-invalid={form.errors.number ? true : undefined}>
                <FieldLabel htmlFor="new-kostenplaats-number">{k.number}</FieldLabel>
                <Input
                    id="new-kostenplaats-number"
                    value={form.data.number}
                    onChange={(event) => form.setData('number', event.target.value)}
                    inputMode="numeric"
                    maxLength={3}
                    pattern="[0-9]{3}"
                    required
                    aria-invalid={form.errors.number ? true : undefined}
                    className="w-20 tabular-nums"
                />
                <FieldError>{form.errors.number && validationMessage(t, form.errors.number)}</FieldError>
            </Field>
        </FormDialog>
    );
}

/** Names the groups of kostenplaatsen, one per range of a hundred numbers; a blank name has no group. */
function Groups({ groups, canConfigure }: { groups: Group[]; canConfigure: boolean }) {
    const t = useMessages();
    const b = t.begroting;
    const form = useForm({ names: Object.fromEntries(groups.map((group) => [group.from, group.name ?? ''])) });
    const range = (from: string) => `${from} – ${from.slice(0, 1)}99`;
    const shown = canConfigure ? groups : groups.filter((group) => group.name !== null);

    if (shown.length === 0) return null;

    return (
        <section aria-labelledby="groepen" className="flex max-w-xl flex-col gap-3">
            <h3 id="groepen" className="font-medium">
                {b.groups}
            </h3>
            <form
                onSubmit={(event) => {
                    event.preventDefault();
                    form.put('/settings/kostenplaatsgroepen', { preserveScroll: true });
                }}
                className="flex flex-col gap-3"
            >
                <div className="overflow-x-auto rounded-lg border">
                    <Table>
                        <TableCaption className="sr-only">{b.groups}</TableCaption>
                        <TableHeader className="bg-muted">
                            <TableRow>
                                <TableHead scope="col" className="w-32">
                                    {b.range}
                                </TableHead>
                                <TableHead scope="col">{t.common.name}</TableHead>
                            </TableRow>
                        </TableHeader>
                        <TableBody>
                            {shown.map((group) => {
                                const error = form.errors[`names.${group.from}` as keyof typeof form.errors];
                                return (
                                    <TableRow key={group.from}>
                                        <TableHead scope="row" className="font-normal tabular-nums">
                                            {range(group.from)}
                                        </TableHead>
                                        <TableCell>
                                            {canConfigure ? (
                                                <>
                                                    <Input
                                                        value={form.data.names[group.from] ?? ''}
                                                        onChange={(event) =>
                                                            form.setData('names', {
                                                                ...form.data.names,
                                                                [group.from]: event.target.value,
                                                            })
                                                        }
                                                        maxLength={100}
                                                        aria-label={b.groupFor(range(group.from))}
                                                        aria-invalid={error ? true : undefined}
                                                    />
                                                    {error && <FieldError>{validationMessage(t, error)}</FieldError>}
                                                </>
                                            ) : (
                                                group.name
                                            )}
                                        </TableCell>
                                    </TableRow>
                                );
                            })}
                        </TableBody>
                    </Table>
                </div>
                {canConfigure && (
                    <Button type="submit" variant="outline" className="self-start" disabled={form.processing}>
                        {t.common.save}
                    </Button>
                )}
            </form>
        </section>
    );
}
