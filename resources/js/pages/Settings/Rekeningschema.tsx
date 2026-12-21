// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, router } from '@inertiajs/react';
import { InfoIcon, PencilIcon, PlusIcon, SearchIcon, TriangleAlertIcon } from 'lucide-react';
import { useEffect, useState } from 'react';

import { type AccountKind, KindBadge } from '@/components/account-link';
import { ClientDataTable } from '@/components/data-table/client-data-table';
import { DataTableColumnHeader } from '@/components/data-table/column-header';
import type { DataTableColumn } from '@/components/data-table/data-table';
import { FormDialog } from '@/components/form-dialog';
import { RgsCodeSelect, type RgsCode, type RgsGroup } from '@/components/rgs-code-select';
import { RowActions, type RowDialog, rowActionsCell } from '@/components/row-actions';
import { SettingsLayout } from '@/components/settings-layout';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Field, FieldDescription, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { InputGroup, InputGroupAddon, InputGroupInput } from '@/components/ui/input-group';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { Switch } from '@/components/ui/switch';
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip';
import { useVerenigingSections } from '@/lib/settings-sections';
import { useMessages, validationMessage } from '@/lang';
import { useForm } from '@/lib/form';

interface ChartAccount {
    id: number;
    number: string;
    name: string;
    nameNl: string;
    nameEn: string;
    rgs: string;
    rgsDescription: string;
    kind: AccountKind;
    enabled: boolean;
    /** Its omzet is exempt from btw, which the pro rata of the herziening counts. */
    vrijgesteld: boolean;
    fitsSide: boolean;
}

interface RgsChoice {
    id: number;
    number: string;
    name: string;
    rgs: string;
    options: RgsCode[];
    chosen: string | null;
}

interface RgsMove {
    version: string;
    confirmed: boolean;
    choices: RgsChoice[];
}

interface Props {
    accounts: ChartAccount[];
    numberLength: number;
    /** The bookable codes of the release, loaded when a dialog asks for them. */
    rgsCodes?: RgsGroup[];
    rgsMove: RgsMove | null;
    canEdit: boolean;
}

const SETTINGS = '/settings/rekeningschema';

const SHOWS = ['alle', 'aan', 'uit'] as const;
type Show = (typeof SHOWS)[number];

// The settings section Rekeningschema: the accounts by rubriek on their RGS codes, which the
// penningmeester adds, edits and switches on or off, and the move to a later RGS release from the
// next boekjaar on (docs/ARCHITECTURE.md 4.8).
export default function Rekeningschema({ accounts, numberLength, rgsCodes, rgsMove, canEdit }: Props) {
    const t = useMessages();
    const r = t.rekeningschema;
    const sections = useVerenigingSections();
    const [search, setSearch] = useState('');
    const [show, setShow] = useState<Show>('alle');
    const longer = [5, 6].filter((digits) => digits > numberLength);
    const needle = search.trim().toLocaleLowerCase();
    const shown = accounts.filter(
        (account) =>
            (show === 'alle' || account.enabled === (show === 'aan')) &&
            (needle === '' ||
                [account.number, account.name, account.rgs, account.rgsDescription].some((text) =>
                    text.toLocaleLowerCase().includes(needle),
                )),
    );

    return (
        <SettingsLayout
            title={t.settings.vereniging.title}
            sections={sections}
            current={SETTINGS}
            action={
                canEdit && (
                    <>
                        <AddAccount numberLength={numberLength} rgsCodes={rgsCodes} />
                        {longer.length > 0 && (
                            <RowActions
                                name={t.settings.vereniging.sections.rekeningschema}
                                actions={[
                                    {
                                        label: r.lengthen,
                                        dialog: (dialog) => (
                                            <NumberLength {...dialog} length={numberLength} longer={longer} />
                                        ),
                                    },
                                ]}
                            />
                        )}
                    </>
                )
            }
            wide
        >
            {rgsMove && <RgsNotice move={rgsMove} canEdit={canEdit} />}
            <div role="search" className="flex flex-wrap items-center gap-2">
                <InputGroup className="w-full sm:w-80">
                    <InputGroupAddon>
                        <SearchIcon />
                    </InputGroupAddon>
                    <InputGroupInput
                        type="search"
                        value={search}
                        onChange={(event) => setSearch(event.target.value)}
                        aria-label={r.searchLabel}
                        placeholder={r.search}
                    />
                </InputGroup>
                <ToggleGroup
                    variant="outline"
                    spacing={0}
                    aria-label={r.show}
                    value={[show]}
                    onValueChange={(value: string[]) => {
                        const next = SHOWS.find((option) => option === value[0]);
                        if (next) setShow(next);
                    }}
                >
                    {SHOWS.map((option) => (
                        <ToggleGroupItem key={option} value={option}>
                            {r.shows[option]}
                        </ToggleGroupItem>
                    ))}
                </ToggleGroup>
            </div>
            {shown.length === 0 ? (
                <p className="text-sm text-muted-foreground">{r.noneFound}</p>
            ) : (
                <Chart accounts={shown} numberLength={numberLength} rgsCodes={rgsCodes} canEdit={canEdit} />
            )}
        </SettingsLayout>
    );
}

function RgsNotice({ move, canEdit }: { move: RgsMove; canEdit: boolean }) {
    const t = useMessages();
    const r = t.rekeningschema.rgsMove;
    const form = useForm({
        version: move.version,
        codes: Object.fromEntries(move.choices.map((choice) => [String(choice.id), choice.chosen ?? ''])),
    });
    const errors: Partial<Record<string, string>> = form.errors;
    const error = (field: string) => errors[field] && validationMessage(t, errors[field]);

    return (
        <Alert variant={canEdit ? 'attention' : 'default'}>
            <InfoIcon />
            <AlertTitle>{move.confirmed ? r.confirmed(move.version) : r.title(move.version)}</AlertTitle>
            <AlertDescription className="flex flex-col gap-4">
                <p>{move.choices.length > 0 ? r.choose : r.automatic}</p>
                {canEdit && (
                    <form
                        className="flex w-full flex-col gap-4"
                        onSubmit={(event) => {
                            event.preventDefault();
                            form.post(`${SETTINGS}/overstap`, { preserveScroll: true });
                        }}
                    >
                        {move.choices.map((choice) => (
                            <div key={choice.id} className="flex flex-col gap-1">
                                <RgsCodeSelect
                                    id={`rgs-${choice.id}`}
                                    name={`codes[${choice.id}]`}
                                    label={r.choiceFor(`${choice.number} ${choice.name}`, choice.rgs)}
                                    groups={[{ code: choice.rgs, description: '', codes: choice.options }]}
                                    defaultValue={choice.chosen}
                                    onValue={(value) =>
                                        form.setData('codes', { ...form.data.codes, [choice.id]: value })
                                    }
                                />
                                {error(`codes.${choice.id}`) && <FieldError>{error(`codes.${choice.id}`)}</FieldError>}
                            </div>
                        ))}
                        {error('version') && <FieldError>{error('version')}</FieldError>}
                        <Button type="submit" className="self-start" disabled={form.processing}>
                            {move.confirmed ? r.change : r.confirm}
                        </Button>
                    </form>
                )}
            </AlertDescription>
        </Alert>
    );
}

/** Makes every account number longer; never shorter, as a shorter number could collide. */
function NumberLength({
    open,
    onOpenChange,
    finalFocus,
    length,
    longer,
}: RowDialog & { length: number; longer: number[] }) {
    const t = useMessages();
    const r = t.rekeningschema;
    const form = useForm({ length: longer[0] ?? length });

    return (
        <FormDialog
            open={open}
            onOpenChange={onOpenChange}
            finalFocus={finalFocus}
            title={r.lengthenTitle}
            line={`${r.numberLength}: ${r.digits(length)}. ${r.lengthenLine}`}
            submit={r.lengthen}
            disabled={form.processing}
            onSubmit={() =>
                form.put(`${SETTINGS}/nummerlengte`, {
                    preserveScroll: true,
                    onSuccess: () => onOpenChange(false),
                })
            }
        >
            <Field data-invalid={form.errors.length ? true : undefined}>
                <FieldLabel htmlFor="number-length">{r.numberLength}</FieldLabel>
                <NativeSelect
                    id="number-length"
                    value={String(form.data.length)}
                    onChange={(event) => form.setData('length', Number(event.target.value))}
                >
                    {longer.map((digits) => (
                        <NativeSelectOption key={digits} value={digits}>
                            {r.digits(digits)}
                        </NativeSelectOption>
                    ))}
                </NativeSelect>
                <FieldError>{form.errors.length && validationMessage(t, form.errors.length)}</FieldError>
            </Field>
        </FormDialog>
    );
}

function Chart({
    accounts,
    numberLength,
    rgsCodes,
    canEdit,
}: {
    accounts: ChartAccount[];
    numberLength: number;
    rgsCodes?: RgsGroup[];
    canEdit: boolean;
}) {
    const t = useMessages();
    const r = t.rekeningschema;
    const rubrieken: Partial<Record<string, string>> = t.account.rubrieken;
    // The refusal of a switch, shown under the account's name.
    const [errors, setErrors] = useState<Partial<Record<number, string>>>({});
    const setError = (id: number, error: string | undefined) => setErrors((all) => ({ ...all, [id]: error }));
    const message = (account: ChartAccount) => {
        const error = errors[account.id];
        return error === undefined ? null : validationMessage(t, error);
    };
    const label = (account: ChartAccount) => `${account.number} ${account.name}`;
    const columns: DataTableColumn<ChartAccount>[] = [
        {
            id: 'nummer',
            accessorKey: 'number',
            header: ({ column }) => <DataTableColumnHeader column={column} title={r.number} />,
            meta: { className: 'w-20 tabular-nums' },
        },
        {
            id: 'naam',
            accessorKey: 'name',
            header: ({ column }) => <DataTableColumnHeader column={column} title={t.common.name} />,
            cell: ({ row }) => {
                const account = row.original;
                const error = message(account);
                return (
                    <>
                        <span className="flex flex-wrap items-center gap-2">
                            {account.name}
                            {!account.enabled && <Badge variant="outline">{r.off}</Badge>}
                            {account.vrijgesteld && <Badge variant="secondary">{r.vrijgesteld}</Badge>}
                            {!account.fitsSide && (
                                <Tooltip>
                                    <TooltipTrigger
                                        render={
                                            <span
                                                tabIndex={0}
                                                aria-label={r.offSide}
                                                className="text-muted-foreground"
                                            />
                                        }
                                    >
                                        <TriangleAlertIcon className="size-4" />
                                    </TooltipTrigger>
                                    <TooltipContent>{r.offSide}</TooltipContent>
                                </Tooltip>
                            )}
                        </span>
                        {error && (
                            <FieldError>
                                {error}
                                {errors[account.id] === 'accountCongressusDebiteuren' && (
                                    <>
                                        {' '}
                                        <Link
                                            href="/settings/koppelingen/mollie"
                                            className="underline underline-offset-4"
                                        >
                                            {r.mollieSettings}
                                        </Link>
                                    </>
                                )}
                            </FieldError>
                        )}
                    </>
                );
            },
        },
        {
            id: 'soort',
            accessorFn: (account) => t.kinds[account.kind],
            header: ({ column }) => <DataTableColumnHeader column={column} title={t.rapporten.kind} />,
            cell: ({ row }) => <KindBadge kind={row.original.kind} />,
            meta: { className: 'hidden md:table-cell' },
        },
        {
            id: 'rgs',
            accessorKey: 'rgs',
            header: ({ column }) => <DataTableColumnHeader column={column} title={r.rgs} />,
            cell: ({ row }) => (
                <span className="flex max-w-64 flex-col">
                    <span className="font-mono text-xs">{row.original.rgs}</span>
                    <span className="truncate text-xs text-muted-foreground" title={row.original.rgsDescription}>
                        {row.original.rgsDescription}
                    </span>
                </span>
            ),
            meta: { className: 'hidden sm:table-cell' },
        },
        {
            id: 'aan',
            accessorFn: (account) => (account.enabled ? 0 : 1),
            header: ({ column }) => <DataTableColumnHeader column={column} title={r.on} />,
            cell: ({ row }) => {
                const account = row.original;
                return (
                    <Switch
                        checked={account.enabled}
                        disabled={!canEdit}
                        aria-label={r.onFor(label(account))}
                        onCheckedChange={(enabled) =>
                            router.patch(
                                `/accounts/${account.id}`,
                                { enabled },
                                {
                                    preserveScroll: true,
                                    onSuccess: () => setError(account.id, undefined),
                                    onError: (refusal) => setError(account.id, refusal.enabled ?? ''),
                                },
                            )
                        }
                    />
                );
            },
            meta: { className: 'w-16' },
        },
        ...(canEdit
            ? [
                  {
                      id: 'acties',
                      header: () => <span className="sr-only">{t.common.actions}</span>,
                      enableSorting: false,
                      meta: { className: rowActionsCell },
                      cell: ({ row }) => (
                          <RowActions
                              name={label(row.original)}
                              actions={[
                                  {
                                      label: r.edit,
                                      icon: PencilIcon,
                                      dialog: (dialog) => (
                                          <AccountDialog
                                              {...dialog}
                                              account={row.original}
                                              numberLength={numberLength}
                                              rgsCodes={rgsCodes}
                                          />
                                      ),
                                  },
                              ]}
                          />
                      ),
                  } satisfies DataTableColumn<ChartAccount>,
              ]
            : []),
    ];

    return (
        <ClientDataTable
            data={accounts}
            columns={columns}
            defaultSort={{ id: 'nummer' }}
            caption={r.caption}
            rowId={(account) => String(account.id)}
            // The hover tint takes the error text under 4.5:1 (WCAG 1.4.3), so a row with an error keeps its background.
            rowClassName={(account) => (message(account) ? 'hover:bg-transparent' : undefined)}
            group={{
                column: 'nummer',
                key: (account) => account.number.charAt(0),
                label: (rubriek) => `${rubriek} · ${rubrieken[rubriek] ?? ''}`,
            }}
        />
    );
}

/** Adds an account under an RGS code. */
function AddAccount({ numberLength, rgsCodes }: { numberLength: number; rgsCodes?: RgsGroup[] }) {
    const t = useMessages();
    const [open, setOpen] = useState(false);

    return (
        <>
            <Button onClick={() => setOpen(true)}>
                <PlusIcon data-icon="inline-start" />
                {t.rekeningschema.add}
            </Button>
            <AccountDialog open={open} onOpenChange={setOpen} numberLength={numberLength} rgsCodes={rgsCodes} />
        </>
    );
}

/** The fields of a new or a changed account; the server's refusals show on their field. */
function AccountDialog({
    account,
    numberLength,
    rgsCodes,
    ...dialog
}: Partial<RowDialog> & {
    open: boolean;
    onOpenChange: (open: boolean) => void;
    account?: ChartAccount;
    numberLength: number;
    rgsCodes?: RgsGroup[];
}) {
    const t = useMessages();
    const r = t.rekeningschema;
    const form = useForm({
        number: account?.number ?? '',
        name: account?.nameNl ?? '',
        name_en: account?.nameEn ?? '',
        rgs_code: account?.rgs ?? '',
        vrijgesteld: account?.vrijgesteld ?? false,
        confirm_side: false,
    });
    const id = account ? `account-${account.id}` : 'account-new';
    const error = (field: keyof typeof form.errors) => form.errors[field] && validationMessage(t, form.errors[field]);

    useEffect(() => {
        if (dialog.open && !rgsCodes) router.reload({ only: ['rgsCodes'] });
    }, [dialog.open, rgsCodes]);

    const done = () => {
        dialog.onOpenChange(false);
        if (!account) form.reset();
    };

    return (
        <FormDialog
            {...dialog}
            title={account ? r.editTitle(`${account.number} ${account.name}`) : r.addTitle}
            submit={t.common.save}
            disabled={form.processing}
            onSubmit={() => {
                const options = { preserveScroll: true, onSuccess: done };
                if (account) form.patch(`/accounts/${account.id}`, options);
                else form.post('/accounts', options);
            }}
        >
            {rgsCodes ? (
                <div className="flex flex-col gap-1">
                    <RgsCodeSelect
                        id={`${id}-rgs`}
                        name="rgs_code"
                        label={r.rgs}
                        groups={rgsCodes}
                        defaultValue={form.data.rgs_code || null}
                        onValue={(value) => form.setData('rgs_code', value)}
                    />
                    {error('rgs_code') && <FieldError>{error('rgs_code')}</FieldError>}
                </div>
            ) : (
                <p className="text-sm text-muted-foreground">{r.loading}</p>
            )}
            <Field data-invalid={form.errors.number ? true : undefined}>
                <FieldLabel htmlFor={`${id}-number`}>{r.number}</FieldLabel>
                <Input
                    id={`${id}-number`}
                    value={form.data.number}
                    onChange={(event) => form.setData('number', event.target.value)}
                    inputMode="numeric"
                    maxLength={numberLength}
                    pattern={`[0-9]{${numberLength}}`}
                    required
                    aria-invalid={form.errors.number ? true : undefined}
                    className="max-w-32 tabular-nums"
                />
                <FieldError>{error('number')}</FieldError>
                {form.errors.number === 'accountSide' && (
                    <Field orientation="horizontal">
                        <Checkbox
                            id={`${id}-confirm`}
                            checked={form.data.confirm_side}
                            onCheckedChange={(checked) => form.setData('confirm_side', checked === true)}
                        />
                        <FieldLabel htmlFor={`${id}-confirm`} className="font-normal">
                            {r.confirmSide}
                        </FieldLabel>
                    </Field>
                )}
            </Field>
            <Field data-invalid={form.errors.name ? true : undefined}>
                <FieldLabel htmlFor={`${id}-name`}>{t.common.name}</FieldLabel>
                <Input
                    id={`${id}-name`}
                    value={form.data.name}
                    onChange={(event) => form.setData('name', event.target.value)}
                    maxLength={100}
                    required
                    aria-invalid={form.errors.name ? true : undefined}
                />
                <FieldError>{error('name')}</FieldError>
            </Field>
            <Field data-invalid={form.errors.name_en ? true : undefined}>
                <FieldLabel htmlFor={`${id}-name-en`}>{r.nameEn}</FieldLabel>
                <Input
                    id={`${id}-name-en`}
                    value={form.data.name_en}
                    onChange={(event) => form.setData('name_en', event.target.value)}
                    maxLength={100}
                    required={Boolean(account)}
                    aria-invalid={form.errors.name_en ? true : undefined}
                />
                {!account && <FieldDescription>{r.nameEnHint}</FieldDescription>}
                <FieldError>{error('name_en')}</FieldError>
            </Field>
            {account?.kind === 'baten' && (
                <Field orientation="horizontal">
                    <Checkbox
                        id={`${id}-vrijgesteld`}
                        checked={form.data.vrijgesteld}
                        onCheckedChange={(checked) => form.setData('vrijgesteld', checked === true)}
                    />
                    <FieldLabel htmlFor={`${id}-vrijgesteld`} className="font-normal">
                        {r.vrijgesteldOmzet}
                    </FieldLabel>
                </Field>
            )}
        </FormDialog>
    );
}
