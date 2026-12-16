// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import {
    CheckIcon,
    CopyIcon,
    DownloadIcon,
    FileTextIcon,
    HashIcon,
    InfoIcon,
    KeyRoundIcon,
    LockIcon,
    PencilIcon,
    PlusIcon,
    Trash2Icon,
    TriangleAlertIcon,
    UserCogIcon,
    UserPlusIcon,
    UserXIcon,
} from 'lucide-react';
import { Link, router } from '@inertiajs/react';
import { createContext, Fragment, useContext, useState, type ComponentProps, type ReactNode } from 'react';

import { type AccountKind, KindBadge } from '@/components/account-link';
import { BoekjaarSelect } from '@/components/boekjaar-select';

import { DatePicker } from '@/components/DatePicker';
import { AmountInput } from '@/components/AmountInput';
import { FormDialog } from '@/components/form-dialog';
import { RowActions, rowActionsCell } from '@/components/row-actions';
import { SettingsLayout } from '@/components/settings-layout';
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
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, FieldContent, FieldGroup, FieldLabel, FieldLegend, FieldSet } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { InputGroup, InputGroupAddon, InputGroupButton, InputGroupInput } from '@/components/ui/input-group';
import { Item, ItemActions, ItemContent, ItemDescription, ItemGroup, ItemMedia, ItemTitle } from '@/components/ui/item';
import { Spinner } from '@/components/ui/spinner';
import { Checkbox as UiCheckbox } from '@/components/ui/checkbox';
import { RadioGroup as UiRadioGroup, RadioGroupItem } from '@/components/ui/radio-group';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Switch as UiSwitch } from '@/components/ui/switch';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { Textarea } from '@/components/ui/textarea';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip';
import { useFormat, useMessages } from '@/lang';
import type { Messages } from '@/lang/nl';

type Section = keyof Messages['settings']['vereniging']['sections'];
type Role = keyof Messages['leden']['roles'];

type Props = { canEdit: boolean } & (
    | { section: 'vereniging'; data: VerenigingData }
    | { section: 'gebruikers'; data: LedenData }
    | { section: 'kostenplaatsen'; data: KostenplaatsenData }
    | { section: 'begroting'; data: BegrotingData }
    | { section: 'rekeningschema'; data: RekeningschemaData }
    | { section: 'boekjaren'; data: BoekjarenData }
    | { section: 'rekeningen'; data: BankData }
    | { section: 'btw'; data: BtwData }
    | { section: 'inloggen'; data: InloggenData }
    | { section: 'koppelingen'; data: KoppelingenData }
    | { section: 'bestuur'; data: BestuurData }
    | { section: 'export'; data: ExportData }
);

// Whether the person may change the settings; the aspirant-penningmeester only reads them.
const Editable = createContext(true);

// Base UI's switch, radio and checkbox are no native controls, so the disabled fieldset below does
// not reach them; these take the same answer from Editable.
function Switch({ disabled, ...props }: ComponentProps<typeof UiSwitch>) {
    return <UiSwitch {...props} disabled={disabled || !useContext(Editable)} />;
}

function RadioGroup({ disabled, ...props }: ComponentProps<typeof UiRadioGroup>) {
    return <UiRadioGroup {...props} disabled={disabled || !useContext(Editable)} />;
}

function Checkbox({ disabled, ...props }: ComponentProps<typeof UiCheckbox>) {
    return <UiCheckbox {...props} disabled={disabled || !useContext(Editable)} />;
}

// The vereniging's settings in shadcn/ui's settings layout, one section per page.
export default function Instellingen(props: Props) {
    const t = useMessages();
    const sections = t.settings.vereniging.sections;
    const href = (key: Section) => `/_fixtures/instellingen/${key}`;
    const { body, action, wide } = sectionBody(props);

    return (
        <SettingsLayout
            title={t.settings.vereniging.title}
            sections={(Object.keys(sections) as Section[]).map((key) => ({ href: href(key), label: sections[key] }))}
            current={href(props.section)}
            action={props.canEdit && action}
            wide={wide}
        >
            <Editable value={props.canEdit}>
                <fieldset disabled={!props.canEdit} className="contents">
                    {body}
                </fieldset>
            </Editable>
        </SettingsLayout>
    );
}

function sectionBody(props: Props): { body: ReactNode; action?: ReactNode; wide?: boolean } {
    switch (props.section) {
        case 'vereniging':
            return { body: <Vereniging {...props.data} /> };
        case 'gebruikers':
            return { body: <Leden {...props.data} />, action: <Invite /> };
        case 'kostenplaatsen':
            return {
                body: <Kostenplaatsen {...props.data} />,
                action: props.data.canManage && <AddKostenplaats groups={props.data.groups} next={props.data.next} />,
            };
        case 'begroting':
            return { body: <Begroting {...props.data} />, wide: true };
        case 'rekeningschema':
            return { body: <Rekeningschema {...props.data} />, action: <AddAccount {...props.data} /> };
        case 'boekjaren':
            return { body: <Boekjaren {...props.data} /> };
        case 'btw':
            return { body: <Btw {...props.data} /> };
        case 'rekeningen':
            return { body: <Bankrekeningen {...props.data} /> };
        case 'inloggen':
            return { body: <Inloggen {...props.data} /> };
        case 'koppelingen':
            return { body: <Koppelingen {...props.data} /> };
        case 'bestuur':
            return { body: <Bestuur {...props.data} /> };
        case 'export':
            return { body: <ExportAndLeave {...props.data} /> };
    }
}

function SaveButton() {
    const t = useMessages();
    return (
        <Button type="submit" className="self-start">
            {t.common.save}
        </Button>
    );
}

interface VerenigingData {
    name: string;
    kvk: string;
    link: string;
    notices: string;
}

function Vereniging({ name, kvk, link, notices }: VerenigingData) {
    const t = useMessages();
    const [copied, setCopied] = useState(false);

    return (
        <form onSubmit={(event) => event.preventDefault()}>
            <FieldGroup>
                <Field>
                    <FieldLabel htmlFor="vereniging-name">{t.vereniging.name}</FieldLabel>
                    <Input id="vereniging-name" defaultValue={name} />
                </Field>
                <Field>
                    <FieldLabel htmlFor="vereniging-kvk">{t.vereniging.kvk}</FieldLabel>
                    <Input
                        id="vereniging-kvk"
                        defaultValue={kvk}
                        inputMode="numeric"
                        className="max-w-40 tabular-nums"
                    />
                </Field>
                <Field>
                    <div className="flex items-center gap-1">
                        <FieldLabel htmlFor="vereniging-link">{t.vereniging.link}</FieldLabel>
                        <Hint text={t.vereniging.linkFixed} />
                    </div>
                    <InputGroup>
                        <InputGroupAddon>
                            <LockIcon />
                        </InputGroupAddon>
                        <InputGroupInput id="vereniging-link" value={link} readOnly />
                        <InputGroupAddon align="inline-end">
                            <InputGroupButton
                                aria-label={copied ? t.ui.copied : t.ui.copy}
                                size="icon-xs"
                                onClick={() => {
                                    void navigator.clipboard.writeText(`https://${link}`).then(() => setCopied(true));
                                }}
                            >
                                {copied ? <CheckIcon /> : <CopyIcon />}
                            </InputGroupButton>
                        </InputGroupAddon>
                    </InputGroup>
                </Field>
                <Field>
                    <FieldLabel htmlFor="vereniging-notices">{t.vereniging.notices}</FieldLabel>
                    <Input id="vereniging-notices" type="email" defaultValue={notices} />
                </Field>
                <SaveButton />
            </FieldGroup>
        </form>
    );
}

/** An info icon whose explanation shows in a tooltip, for the one line a control may need. */
function Hint({ text }: { text: string }) {
    return (
        <Tooltip>
            <TooltipTrigger render={<Button variant="ghost" size="icon-xs" aria-label={text} />}>
                <InfoIcon />
            </TooltipTrigger>
            <TooltipContent className="max-w-64">{text}</TooltipContent>
        </Tooltip>
    );
}

interface Person {
    name: string;
    email: string;
    role: Role;
    mayBook?: boolean;
}

interface LedenData {
    people: Person[];
}

function Leden({ people }: LedenData) {
    const t = useMessages();

    return (
        <div className="overflow-x-auto rounded-lg border">
            <Table>
                <TableCaption className="sr-only">{t.leden.caption}</TableCaption>
                <TableHeader className="bg-muted">
                    <TableRow>
                        <TableHead scope="col">{t.common.name}</TableHead>
                        <TableHead scope="col">{t.leden.role}</TableHead>
                        <TableHead scope="col">{t.leden.mayBook}</TableHead>
                        <TableHead scope="col">
                            <span className="sr-only">{t.common.actions}</span>
                        </TableHead>
                    </TableRow>
                </TableHeader>
                <TableBody>
                    {people.map((person) => (
                        <TableRow key={person.email}>
                            <TableCell>
                                <div className="font-medium">{person.name}</div>
                                <div className="text-muted-foreground">{person.email}</div>
                            </TableCell>
                            <TableCell>
                                <Badge variant={person.role === 'penningmeester' ? 'default' : 'secondary'}>
                                    {t.leden.roles[person.role]}
                                </Badge>
                            </TableCell>
                            <TableCell>
                                {person.role === 'penningmeester' || person.role === 'bestuur' ? (
                                    <Switch
                                        defaultChecked={person.mayBook}
                                        disabled={person.role === 'penningmeester'}
                                        aria-label={t.leden.mayBookFor(person.name)}
                                    />
                                ) : (
                                    <span className="text-muted-foreground">—</span>
                                )}
                            </TableCell>
                            <TableCell className={rowActionsCell}>
                                <RowActions
                                    name={person.name}
                                    actions={[
                                        { label: t.leden.changeRole, icon: UserCogIcon, onSelect: () => undefined },
                                        {
                                            label: t.common.remove,
                                            icon: Trash2Icon,
                                            destructive: true,
                                            onSelect: () => undefined,
                                        },
                                    ]}
                                />
                            </TableCell>
                        </TableRow>
                    ))}
                </TableBody>
            </Table>
        </div>
    );
}

function Invite() {
    const t = useMessages();
    const roles = Object.entries(t.leden.roles).map(([value, label]) => ({ value, label }));

    return (
        <FormDialog
            trigger={
                <Button>
                    <UserPlusIcon data-icon="inline-start" />
                    {t.leden.invite}
                </Button>
            }
            title={t.leden.inviteTitle}
            submit={t.leden.invite}
        >
            <Field>
                <FieldLabel htmlFor="invite-email">{t.common.email}</FieldLabel>
                <Input id="invite-email" type="email" required />
            </Field>
            <Field>
                <FieldLabel htmlFor="invite-role">{t.leden.role}</FieldLabel>
                <Select items={roles}>
                    <SelectTrigger id="invite-role">
                        <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                        {roles.map((role) => (
                            <SelectItem key={role.value} value={role.value}>
                                {role.label}
                            </SelectItem>
                        ))}
                    </SelectContent>
                </Select>
            </Field>
        </FormDialog>
    );
}

interface ChartAccount {
    number: string;
    name: string;
    rgs: string;
    kind: AccountKind;
    on: boolean;
}

interface RekeningschemaData {
    accounts: ChartAccount[];
}

function Rekeningschema({ accounts }: RekeningschemaData) {
    const t = useMessages();
    const rubrieken: Partial<Record<string, string>> = t.account.rubrieken;
    const groups = [...Map.groupBy(accounts, (account) => account.number.charAt(0))];

    return (
        <div className="overflow-x-auto rounded-lg border">
            <Table>
                <TableCaption className="sr-only">{t.rekeningschema.caption}</TableCaption>
                <TableHeader className="bg-muted">
                    <TableRow>
                        <TableHead scope="col" className="w-20">
                            {t.rekeningschema.number}
                        </TableHead>
                        <TableHead scope="col">{t.common.name}</TableHead>
                        <TableHead scope="col" className="hidden md:table-cell">
                            {t.rapporten.kind}
                        </TableHead>
                        <TableHead scope="col" className="hidden sm:table-cell">
                            {t.rekeningschema.rgs}
                        </TableHead>
                        <TableHead scope="col" className="w-16">
                            {t.rekeningschema.on}
                        </TableHead>
                    </TableRow>
                </TableHeader>
                {groups.map(([rubriek, items]) => (
                    <TableBody key={rubriek}>
                        <TableRow className="bg-muted/50">
                            <TableHead scope="colgroup" colSpan={5} className="font-semibold">
                                {rubriek} · {rubrieken[rubriek]}
                            </TableHead>
                        </TableRow>
                        {items.map((account) => (
                            <TableRow key={account.number}>
                                <TableCell className="tabular-nums">{account.number}</TableCell>
                                <TableCell className="whitespace-normal">
                                    <Link
                                        href={`/_fixtures/rekening?nummer=${account.number}`}
                                        className="underline-offset-4 hover:underline"
                                    >
                                        {account.name}
                                    </Link>
                                </TableCell>
                                <TableCell className="hidden md:table-cell">
                                    <KindBadge kind={account.kind} />
                                </TableCell>
                                <TableCell className="hidden font-mono text-xs sm:table-cell">{account.rgs}</TableCell>
                                <TableCell>
                                    <Switch
                                        defaultChecked={account.on}
                                        aria-label={t.rekeningschema.onFor(`${account.number} ${account.name}`)}
                                    />
                                </TableCell>
                            </TableRow>
                        ))}
                    </TableBody>
                ))}
            </Table>
        </div>
    );
}

function AddAccount({ accounts }: RekeningschemaData) {
    const t = useMessages();
    const codes = [...new Set(accounts.map((account) => account.rgs))].map((value) => ({ value, label: value }));

    return (
        <FormDialog
            trigger={
                <Button>
                    <PlusIcon data-icon="inline-start" />
                    {t.rekeningschema.add}
                </Button>
            }
            title={t.rekeningschema.addTitle}
            submit={t.common.save}
        >
            <Field>
                <FieldLabel htmlFor="account-rgs">{t.rekeningschema.rgs}</FieldLabel>
                <Select items={codes}>
                    <SelectTrigger id="account-rgs" className="font-mono">
                        <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                        {codes.map((code) => (
                            <SelectItem key={code.value} value={code.value} className="font-mono">
                                {code.label}
                            </SelectItem>
                        ))}
                    </SelectContent>
                </Select>
            </Field>
            <Field>
                <FieldLabel htmlFor="account-number">{t.rekeningschema.number}</FieldLabel>
                <Input id="account-number" inputMode="numeric" className="max-w-32 tabular-nums" required />
            </Field>
            <Field>
                <FieldLabel htmlFor="account-name">{t.common.name}</FieldLabel>
                <Input id="account-name" required />
            </Field>
        </FormDialog>
    );
}

type BoekjaarStatus = keyof Messages['boekjaren']['status'];

interface Boekjaar {
    year: string;
    from: string;
    to: string;
    status: BoekjaarStatus;
    alv?: string;
}

interface BoekjarenData {
    boekjaren: Boekjaar[];
}

function Boekjaren({ boekjaren }: BoekjarenData) {
    const t = useMessages();
    const format = useFormat();
    const [dialog, setDialog] = useState<{ kind: 'close' | 'reopen' | 'adopt'; year: string } | null>(null);
    const close = (open: boolean) => !open && setDialog(null);

    return (
        <>
            <div className="overflow-x-auto rounded-lg border">
                <Table>
                    <TableCaption className="sr-only">{t.boekjaren.caption}</TableCaption>
                    <TableHeader className="bg-muted">
                        <TableRow>
                            <TableHead scope="col">{t.common.boekjaar}</TableHead>
                            <TableHead scope="col" className="hidden sm:table-cell">
                                {t.boekjaren.period}
                            </TableHead>
                            <TableHead scope="col">{t.common.status}</TableHead>
                            <TableHead scope="col">
                                <span className="sr-only">{t.common.actions}</span>
                            </TableHead>
                        </TableRow>
                    </TableHeader>
                    <TableBody>
                        {boekjaren.map((boekjaar) => (
                            <TableRow key={boekjaar.year}>
                                <TableHead scope="row" className="font-medium tabular-nums">
                                    {boekjaar.year}
                                </TableHead>
                                <TableCell className="hidden tabular-nums sm:table-cell">
                                    {format.date(boekjaar.from)} – {format.date(boekjaar.to)}
                                </TableCell>
                                <TableCell>
                                    <Badge
                                        variant={
                                            boekjaar.status === 'open'
                                                ? 'default'
                                                : boekjaar.status === 'afgesloten'
                                                  ? 'secondary'
                                                  : 'outline'
                                        }
                                    >
                                        {boekjaar.status === 'afgesloten' ? (
                                            <LockIcon />
                                        ) : boekjaar.status === 'vastgesteld' ? (
                                            <CheckIcon />
                                        ) : null}
                                        {t.boekjaren.status[boekjaar.status]}
                                    </Badge>
                                    {boekjaar.alv && (
                                        <div className="mt-1 text-muted-foreground">
                                            {t.boekjaren.adoptedOn(format.date(boekjaar.alv))}
                                        </div>
                                    )}
                                </TableCell>
                                <TableCell className="text-right">
                                    <div className="flex justify-end gap-2">
                                        {boekjaar.status === 'open' && (
                                            <Fragment>
                                                <Button
                                                    variant="ghost"
                                                    size="sm"
                                                    nativeButton={false}
                                                    render={<Link href="/_fixtures/beginbalans" />}
                                                >
                                                    {t.navigation.beginbalans}
                                                </Button>
                                                <Button
                                                    variant="outline"
                                                    size="sm"
                                                    onClick={() => setDialog({ kind: 'close', year: boekjaar.year })}
                                                >
                                                    {t.boekjaren.close}
                                                </Button>
                                            </Fragment>
                                        )}
                                        {boekjaar.status === 'afgesloten' && (
                                            <Fragment>
                                                <Button
                                                    variant="outline"
                                                    size="sm"
                                                    onClick={() => setDialog({ kind: 'reopen', year: boekjaar.year })}
                                                >
                                                    {t.boekjaren.reopen}
                                                </Button>
                                                <Button
                                                    size="sm"
                                                    onClick={() => setDialog({ kind: 'adopt', year: boekjaar.year })}
                                                >
                                                    {t.boekjaren.adopt}
                                                </Button>
                                            </Fragment>
                                        )}
                                    </div>
                                </TableCell>
                            </TableRow>
                        ))}
                    </TableBody>
                </Table>
            </div>
            <AlertDialog open={dialog?.kind === 'close'} onOpenChange={close}>
                <AlertDialogContent>
                    <AlertDialogHeader>
                        <AlertDialogTitle>{t.boekjaren.closeTitle(dialog?.year ?? '')}</AlertDialogTitle>
                        <AlertDialogDescription>{t.boekjaren.closeLine}</AlertDialogDescription>
                    </AlertDialogHeader>
                    <AlertDialogFooter>
                        <AlertDialogCancel>{t.common.cancel}</AlertDialogCancel>
                        <AlertDialogAction>{t.boekjaren.close}</AlertDialogAction>
                    </AlertDialogFooter>
                </AlertDialogContent>
            </AlertDialog>
            <FormDialog
                open={dialog?.kind === 'reopen'}
                onOpenChange={close}
                title={t.boekjaren.reopenTitle(dialog?.year ?? '')}
                submit={t.boekjaren.reopen}
            >
                <Field>
                    <FieldLabel htmlFor="reopen-reason">{t.declaraties.reason}</FieldLabel>
                    <Textarea id="reopen-reason" required />
                </Field>
            </FormDialog>
            <FormDialog
                open={dialog?.kind === 'adopt'}
                onOpenChange={close}
                title={t.boekjaren.adoptTitle(dialog?.year ?? '')}
                submit={t.boekjaren.adopt}
            >
                <DatePicker name="alv" label={t.boekjaren.alvDate} />
            </FormDialog>
        </>
    );
}

interface BtwData {
    liable: boolean;
    period: keyof Messages['btw']['periods'];
}

function Btw({ liable, period }: BtwData) {
    const t = useMessages();
    const periods = Object.entries(t.btw.periods).map(([value, label]) => ({ value, label }));

    return (
        <form onSubmit={(event) => event.preventDefault()}>
            <FieldGroup>
                <FieldSet>
                    <FieldLegend variant="label">{t.btw.liable}</FieldLegend>
                    <RadioGroup defaultValue={liable ? 'yes' : 'no'}>
                        <Field orientation="horizontal">
                            <RadioGroupItem value="yes" id="btw-yes" />
                            <FieldLabel htmlFor="btw-yes" className="font-normal">
                                {t.btw.liableYes}
                            </FieldLabel>
                        </Field>
                        <Field orientation="horizontal">
                            <RadioGroupItem value="no" id="btw-no" />
                            <FieldLabel htmlFor="btw-no" className="font-normal">
                                {t.btw.liableNo}
                            </FieldLabel>
                        </Field>
                    </RadioGroup>
                </FieldSet>
                <Field>
                    <FieldLabel htmlFor="btw-period">{t.btw.period}</FieldLabel>
                    <Select defaultValue={period} items={periods}>
                        <SelectTrigger id="btw-period" className="w-48">
                            <SelectValue />
                        </SelectTrigger>
                        <SelectContent>
                            {periods.map((item) => (
                                <SelectItem key={item.value} value={item.value}>
                                    {item.label}
                                </SelectItem>
                            ))}
                        </SelectContent>
                    </Select>
                </Field>
                <SaveButton />
            </FieldGroup>
        </form>
    );
}

interface BankData {
    accounts: {
        name: string;
        iban: string | null;
        ledger: string;
        kostenplaats: string | null;
        statement: string | null;
    }[];
}

function Bankrekeningen({ accounts }: BankData) {
    const t = useMessages();
    const format = useFormat();

    return (
        <div className="flex flex-col gap-4">
            <div className="overflow-x-auto rounded-lg border">
                <Table>
                    <TableCaption className="sr-only">{t.bankrekeningen.caption}</TableCaption>
                    <TableHeader className="bg-muted">
                        <TableRow>
                            <TableHead scope="col">{t.common.name}</TableHead>
                            <TableHead scope="col">{t.bankrekeningen.ledger}</TableHead>
                            <TableHead scope="col" className="hidden sm:table-cell">
                                {t.bankrekeningen.lastStatement}
                            </TableHead>
                        </TableRow>
                    </TableHeader>
                    <TableBody>
                        {accounts.map((account) => (
                            <TableRow key={account.ledger}>
                                <TableCell>
                                    <div className="font-medium">{account.name}</div>
                                    {account.iban && (
                                        <div className="text-muted-foreground tabular-nums">{account.iban}</div>
                                    )}
                                </TableCell>
                                <TableCell>
                                    <div className="tabular-nums">{account.ledger}</div>
                                    {account.kostenplaats && (
                                        <div className="text-muted-foreground">{account.kostenplaats}</div>
                                    )}
                                </TableCell>
                                <TableCell className="hidden tabular-nums sm:table-cell">
                                    {account.statement ? format.date(account.statement) : ''}
                                </TableCell>
                            </TableRow>
                        ))}
                    </TableBody>
                </Table>
            </div>
            <Button variant="outline" className="self-start">
                <PlusIcon data-icon="inline-start" />
                {t.bankrekeningen.add}
            </Button>
        </div>
    );
}

interface InloggenData {
    issuer: string;
    domains: { name: string; verified: boolean }[];
    securityKey: boolean;
}

function Inloggen({ issuer, domains, securityKey }: InloggenData) {
    const t = useMessages();

    return (
        <form onSubmit={(event) => event.preventDefault()}>
            <FieldGroup>
                <Field>
                    <FieldLabel htmlFor="issuer">{t.inloggen.issuer}</FieldLabel>
                    <Input id="issuer" type="url" defaultValue={issuer} />
                </Field>
                <FieldSet>
                    <FieldLegend variant="label">{t.inloggen.domains}</FieldLegend>
                    <ItemGroup className="gap-2">
                        {domains.map((domain) => (
                            <Item key={domain.name} variant="outline" size="sm">
                                <ItemContent>
                                    <ItemTitle>{domain.name}</ItemTitle>
                                </ItemContent>
                                <ItemActions>
                                    <Badge variant={domain.verified ? 'secondary' : 'outline'}>
                                        {domain.verified ? <CheckIcon /> : <TriangleAlertIcon />}
                                        {domain.verified ? t.inloggen.verified : t.inloggen.unverified}
                                    </Badge>
                                </ItemActions>
                            </Item>
                        ))}
                    </ItemGroup>
                    <Button type="button" variant="outline" className="self-start">
                        <PlusIcon data-icon="inline-start" />
                        {t.inloggen.addDomain}
                    </Button>
                </FieldSet>
                <Field orientation="horizontal">
                    <FieldContent>
                        <div className="flex items-center gap-1">
                            <FieldLabel htmlFor="security-key">{t.inloggen.securityKey}</FieldLabel>
                            <Hint text={t.inloggen.securityKeyWhy} />
                        </div>
                    </FieldContent>
                    <Switch id="security-key" defaultChecked={securityKey} />
                </Field>
                <SaveButton />
            </FieldGroup>
        </form>
    );
}

interface KostenplaatsenData {
    kostenplaatsen: {
        id: number;
        number: string;
        name: string;
        fixed?: boolean;
        active: boolean;
        /** Booking lines use it, so it cannot be deleted. */
        used: boolean;
        commissie: boolean;
    }[];
    /** One name per range of a hundred kostenplaats numbers; `from` is its first number, `next` the number a new one gets. */
    groups: { from: string; name: string; next: string | null }[];
    /** The number a new kostenplaats gets while the vereniging has no groups. */
    next: string;
    /** Only the penningmeester manages the kostenplaatsen and their subkostenplaatsen. */
    canManage: boolean;
    subkostenplaatsen: {
        on: boolean;
        /** `kostenplaats` is the number of the kostenplaats; `number` the two digits within it. */
        list: { id: number; kostenplaats: string; number: string; name: string; active: boolean; used: boolean }[];
    };
}

interface BegrotingData {
    boekjaar: string;
    /** The begrote baten and lasten per kostenplaats in the version shown, and the saldo the server computed. */
    kostenplaatsen: { id: number; number: string; name: string; baten: number; lasten: number; saldo: number }[];
    /** The begrote lasten for Onvoorzien, which belong to no kostenplaats. */
    onvoorzien: number;
    /** The budget version shown, its siblings dated by their ALV, and whether this one may change. */
    version: string;
    versions: { key: string; name: string; decided: string; current: boolean }[];
    editable: boolean;
}

type Shown = keyof Messages['kostenplaatsen']['shown'];

/** Places a kostenplaats or subkostenplaats under the chosen filter. */
const visible = (shown: Shown, active: boolean) => shown === 'all' || (shown === 'active') === active;

/**
 * The ⋯ menu of a kostenplaats or subkostenplaats: rename, renumber, switch on or off, and delete
 * while no booking line uses it.
 */
function PlaceActions({
    id,
    name,
    number,
    prefix,
    digits,
    active,
    commissie,
    fixed = false,
    inUse,
    renameTitle,
}: {
    id: string;
    name: string;
    number: string;
    prefix?: string;
    digits: number;
    active: boolean;
    /** Only a kostenplaats can be a commissie. */
    commissie?: boolean;
    fixed?: boolean;
    inUse?: string;
    renameTitle: string;
}) {
    const t = useMessages();
    const k = t.kostenplaatsen;
    const [on, setOn] = useState(active);
    const [isCommissie, setCommissie] = useState(commissie === true);

    return (
        <RowActions
            name={name}
            actions={[
                {
                    label: t.common.rename,
                    icon: PencilIcon,
                    disabled: fixed,
                    dialog: (dialog) => (
                        <FormDialog {...dialog} title={renameTitle} submit={t.common.save}>
                            <Field>
                                <FieldLabel htmlFor={`${id}-name`}>{t.common.name}</FieldLabel>
                                <Input id={`${id}-name`} name="name" defaultValue={name} required />
                            </Field>
                        </FormDialog>
                    ),
                },
                {
                    label: k.renumber,
                    icon: HashIcon,
                    dialog: (dialog) => (
                        <FormDialog {...dialog} title={k.renumberOf(name)} submit={t.common.save}>
                            <Field>
                                <FieldLabel htmlFor={`${id}-number`}>{k.number}</FieldLabel>
                                <InputGroup className="w-28">
                                    {prefix && (
                                        <InputGroupAddon className="pr-0 tabular-nums">{prefix}</InputGroupAddon>
                                    )}
                                    <InputGroupInput
                                        id={`${id}-number`}
                                        name="number"
                                        defaultValue={number}
                                        inputMode="numeric"
                                        maxLength={digits}
                                        pattern={`[0-9]{${digits}}`}
                                        required
                                        className="tabular-nums"
                                    />
                                </InputGroup>
                            </Field>
                        </FormDialog>
                    ),
                },
                ...(commissie === undefined
                    ? []
                    : [{ label: k.commissie, checked: isCommissie, onCheckedChange: setCommissie }]),
                { label: k.active, checked: on, onCheckedChange: setOn, disabled: fixed },
                {
                    label: t.common.remove,
                    icon: Trash2Icon,
                    destructive: true,
                    disabled: fixed || inUse !== undefined,
                    hint: inUse,
                    onSelect: () => undefined,
                },
            ]}
        />
    );
}

function Kostenplaatsen({ kostenplaatsen, groups, canManage, subkostenplaatsen }: KostenplaatsenData) {
    const t = useMessages();
    const k = t.kostenplaatsen;
    const [shown, setShown] = useState<Shown>('all');
    const shownItems = (Object.keys(k.shown) as Shown[]).map((value) => ({ value, label: k.shown[value] }));

    return (
        <form onSubmit={(event) => event.preventDefault()} className="flex flex-col gap-8">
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
                            {canManage && (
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
                                    <TableHead scope="row" className="font-normal">
                                        <span className="flex items-center gap-2">
                                            {kostenplaats.name}
                                            {kostenplaats.commissie && <Badge variant="secondary">{k.commissie}</Badge>}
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
                                    {canManage && (
                                        <TableCell className={rowActionsCell}>
                                            <PlaceActions
                                                id={`kostenplaats-${kostenplaats.id}`}
                                                name={kostenplaats.name}
                                                number={kostenplaats.number}
                                                digits={3}
                                                active={kostenplaats.active}
                                                commissie={kostenplaats.commissie}
                                                fixed={kostenplaats.fixed === true}
                                                inUse={kostenplaats.used ? k.inUse : undefined}
                                                renameTitle={k.renameTitle}
                                            />
                                        </TableCell>
                                    )}
                                </TableRow>
                            ))}
                    </TableBody>
                </Table>
            </div>
            <Groups groups={groups} canManage={canManage} />
            <Subkostenplaatsen
                {...subkostenplaatsen}
                shown={shown}
                canManage={canManage}
                kostenplaatsen={kostenplaatsen.map(({ number, name }) => ({ number, name }))}
            />
        </form>
    );
}

/** The budget per kostenplaats in one version, editable while it is the current one. */
function Begroting({ boekjaar, kostenplaatsen, onvoorzien, version, versions, editable }: BegrotingData) {
    const t = useMessages();
    const b = t.begroting;
    const { money } = useFormat();
    const canManage = useContext(Editable);
    const amount = (name: string, label: string, cents: number) =>
        editable ? (
            <AmountInput name={name} label={label} labelClassName="sr-only" defaultCents={cents} required />
        ) : (
            money(cents)
        );

    return (
        <form onSubmit={(event) => event.preventDefault()} className="flex flex-col gap-6">
            <BudgetVersions version={version} versions={versions} canManage={canManage} />
            <div className="overflow-x-auto rounded-lg border">
                <Table>
                    <TableCaption className="sr-only">{b.form(boekjaar)}</TableCaption>
                    <TableHeader className="bg-muted">
                        <TableRow>
                            <TableHead scope="col">{t.common.kostenplaats}</TableHead>
                            <TableHead scope="col" className="w-44 text-right">
                                {b.begroteBaten}
                            </TableHead>
                            <TableHead scope="col" className="w-44 text-right">
                                {b.begroteLasten}
                            </TableHead>
                            <TableHead scope="col" className="w-36 text-right">
                                {b.saldo}
                            </TableHead>
                        </TableRow>
                    </TableHeader>
                    <TableBody>
                        {kostenplaatsen.map((kostenplaats) => (
                            <TableRow key={kostenplaats.id}>
                                <TableHead scope="row" className="font-normal">
                                    <span className="text-muted-foreground tabular-nums">{kostenplaats.number}</span>{' '}
                                    {kostenplaats.name}
                                </TableHead>
                                <TableCell className="text-right tabular-nums">
                                    {amount(
                                        `baten[${kostenplaats.id}]`,
                                        b.batenFor(kostenplaats.name),
                                        kostenplaats.baten,
                                    )}
                                </TableCell>
                                <TableCell className="text-right tabular-nums">
                                    {amount(
                                        `lasten[${kostenplaats.id}]`,
                                        b.lastenFor(kostenplaats.name),
                                        kostenplaats.lasten,
                                    )}
                                </TableCell>
                                <TableCell className="text-right tabular-nums">{money(kostenplaats.saldo)}</TableCell>
                            </TableRow>
                        ))}
                        <TableRow>
                            <TableHead scope="row" className="font-normal">
                                {b.onvoorzien}
                            </TableHead>
                            <TableCell />
                            <TableCell className="text-right tabular-nums">
                                {amount('onvoorzien', b.lastenFor(b.onvoorzien), onvoorzien)}
                            </TableCell>
                            <TableCell />
                        </TableRow>
                    </TableBody>
                </Table>
            </div>
            {editable && (
                <Button type="submit" className="self-start">
                    {t.common.save}
                </Button>
            )}
        </form>
    );
}

/** Picks the budget version shown; the penningmeester starts a new one, dated by its ALV. */
function BudgetVersions({
    version,
    versions,
    canManage,
}: Pick<BegrotingData, 'version' | 'versions'> & { canManage: boolean }) {
    const t = useMessages();
    const b = t.begroting;
    const { date } = useFormat();
    const items = versions.map((v) => ({ value: v.key, label: b.versionOf(v.name, date(v.decided)) }));

    return (
        <div className="flex flex-wrap items-end gap-2">
            <Field orientation="horizontal" className="w-auto">
                <FieldLabel htmlFor="budget-version" className="flex-none">
                    {b.version}
                </FieldLabel>
                <Select
                    items={items}
                    value={version}
                    onValueChange={(value: string | null) =>
                        value && router.reload({ data: { versie: value }, only: ['data'] })
                    }
                >
                    <SelectTrigger id="budget-version" className="w-72">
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
            {canManage && (
                <FormDialog
                    trigger={
                        <Button type="button" variant="outline">
                            <PlusIcon data-icon="inline-start" />
                            {b.newVersion}
                        </Button>
                    }
                    title={b.newVersion}
                    line={b.newVersionLine}
                    submit={t.common.save}
                >
                    <Field>
                        <FieldLabel htmlFor="version-name">{t.common.name}</FieldLabel>
                        <Input id="version-name" name="name" required />
                    </Field>
                    <DatePicker name="decided" label={b.decidedOn} />
                </FormDialog>
            )}
        </div>
    );
}

/** Names the groups of kostenplaatsen, one per range of a hundred numbers. */
function Groups({ groups, canManage }: { groups: KostenplaatsenData['groups']; canManage: boolean }) {
    const t = useMessages();
    const b = t.begroting;
    const range = (from: string) => `${from} – ${from.slice(0, 1)}99`;

    return (
        <section aria-labelledby="groepen" className="flex max-w-xl flex-col gap-3">
            <h3 id="groepen" className="font-medium">
                {b.groups}
            </h3>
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
                        {groups.map((group) => (
                            <TableRow key={group.from}>
                                <TableHead scope="row" className="font-normal tabular-nums">
                                    {range(group.from)}
                                </TableHead>
                                <TableCell>
                                    {canManage ? (
                                        <Input
                                            name={`groep[${group.from}]`}
                                            defaultValue={group.name}
                                            aria-label={b.groupFor(range(group.from))}
                                            required
                                        />
                                    ) : (
                                        group.name
                                    )}
                                </TableCell>
                            </TableRow>
                        ))}
                    </TableBody>
                </Table>
            </div>
        </section>
    );
}

/** Turns the subkostenplaatsen on for the vereniging and lists them per kostenplaats (docs/ARCHITECTURE.md 4.5). */
function Subkostenplaatsen({
    on,
    list,
    shown,
    canManage,
    kostenplaatsen,
}: KostenplaatsenData['subkostenplaatsen'] & {
    shown: Shown;
    canManage: boolean;
    kostenplaatsen: { number: string; name: string }[];
}) {
    const t = useMessages();
    const a = t.subkostenplaatsen;
    const k = t.kostenplaatsen;
    const [enabled, setEnabled] = useState(on);
    const names = new Map(kostenplaatsen.map(({ number, name }) => [number, name]));

    return (
        <section aria-labelledby="subkostenplaatsen" className="flex flex-col gap-4">
            <div className="flex flex-wrap items-center gap-3">
                <Switch
                    checked={enabled}
                    onCheckedChange={setEnabled}
                    disabled={!canManage}
                    aria-labelledby="subkostenplaatsen"
                />
                <h3 id="subkostenplaatsen" className="font-medium">
                    {a.setting}
                </h3>
                {enabled && canManage && <AddSubkostenplaats kostenplaatsen={kostenplaatsen} />}
            </div>
            {enabled && (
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
                                {canManage && (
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
                                        {canManage && (
                                            <TableCell className={rowActionsCell}>
                                                <PlaceActions
                                                    id={`subkostenplaats-${sub.id}`}
                                                    name={sub.name}
                                                    number={sub.number}
                                                    prefix={`${sub.kostenplaats}.`}
                                                    digits={2}
                                                    active={sub.active}
                                                    inUse={sub.used ? a.inUse : undefined}
                                                    renameTitle={a.renameTitle}
                                                />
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
 * Adds a kostenplaats by name and group; the number comes filled in as the next free one in the
 * group, and may be changed.
 */
function AddKostenplaats({ groups, next }: Pick<KostenplaatsenData, 'groups' | 'next'>) {
    const t = useMessages();
    const open = groups.filter((group) => group.next !== null);
    const [group, setGroup] = useState(open[0]?.from ?? '');
    const [number, setNumber] = useState(open[0]?.next ?? next);
    const items = open.map((item) => ({ value: item.from, label: `${item.from} ${item.name}` }));

    return (
        <FormDialog
            trigger={
                <Button>
                    <PlusIcon data-icon="inline-start" />
                    {t.kostenplaatsen.add}
                </Button>
            }
            title={t.kostenplaatsen.add}
            submit={t.common.save}
        >
            <Field>
                <FieldLabel htmlFor="new-kostenplaats">{t.common.name}</FieldLabel>
                <Input id="new-kostenplaats" name="name" required />
            </Field>
            {items.length > 0 && (
                <Field>
                    <FieldLabel htmlFor="new-kostenplaats-group">{t.kostenplaatsen.group}</FieldLabel>
                    <Select
                        name="group"
                        items={items}
                        value={group}
                        onValueChange={(value: string | null) => {
                            if (value === null) return;
                            setGroup(value);
                            setNumber(open.find((item) => item.from === value)?.next ?? next);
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
            <Field>
                <FieldLabel htmlFor="new-kostenplaats-number">{t.kostenplaatsen.number}</FieldLabel>
                <Input
                    id="new-kostenplaats-number"
                    name="number"
                    value={number}
                    onChange={(event) => setNumber(event.target.value)}
                    inputMode="numeric"
                    maxLength={3}
                    pattern="[0-9]{3}"
                    required
                    className="w-20 tabular-nums"
                />
            </Field>
        </FormDialog>
    );
}

/** Adds a subkostenplaats by name under a kostenplaats; it gets the next free number there. */
function AddSubkostenplaats({ kostenplaatsen }: { kostenplaatsen: { number: string; name: string }[] }) {
    const t = useMessages();
    const items = kostenplaatsen.map(({ number, name }) => ({ value: number, label: `${number} ${name}` }));
    return (
        <FormDialog
            trigger={
                <Button variant="outline" size="sm" className="ml-auto">
                    <PlusIcon data-icon="inline-start" />
                    {t.subkostenplaatsen.add}
                </Button>
            }
            title={t.subkostenplaatsen.add}
            submit={t.common.save}
        >
            <Field>
                <FieldLabel htmlFor="subkostenplaats-kostenplaats">{t.common.kostenplaats}</FieldLabel>
                <Select name="kostenplaats" items={items} defaultValue={items[0]?.value}>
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
            </Field>
            <Field>
                <FieldLabel htmlFor="new-subkostenplaats">{t.common.name}</FieldLabel>
                <Input id="new-subkostenplaats" required />
            </Field>
        </FormDialog>
    );
}

interface KoppelingenData {
    congressus: {
        issuer: boolean;
        apiKey: { stored: string; expires: string } | null;
        groups: { group: string; role: Role }[];
    };
    mollie: { connected: boolean };
}

function Koppelingen({ congressus, mollie }: KoppelingenData) {
    const t = useMessages();
    const x = t.koppelingenExtra;
    const { date } = useFormat();
    const roles = (Object.keys(t.leden.roles) as Role[]).map((value) => ({ value, label: t.leden.roles[value] }));

    return (
        <div className="flex flex-col gap-6">
            <Card>
                <CardHeader>
                    <CardTitle>{t.koppelingen.names.congressus}</CardTitle>
                    <CardDescription>
                        {congressus.apiKey ? t.koppelingen.connected : t.koppelingen.notConnected}
                    </CardDescription>
                </CardHeader>
                <CardContent className="flex flex-col gap-6">
                    <form onSubmit={(event) => event.preventDefault()}>
                        <FieldGroup>
                            <Field>
                                <div className="flex items-center gap-1">
                                    <FieldLabel htmlFor="api-key">{x.apiKey}</FieldLabel>
                                    <Hint text={x.apiKeyNever} />
                                </div>
                                {congressus.apiKey ? (
                                    <Item variant="outline" size="sm">
                                        <ItemContent>
                                            <ItemTitle className="font-mono">••••••••••••</ItemTitle>
                                            <ItemDescription>
                                                {x.apiKeyStored(date(congressus.apiKey.stored))} ·{' '}
                                                {x.apiKeyExpires(date(congressus.apiKey.expires))}
                                            </ItemDescription>
                                        </ItemContent>
                                        <ItemActions>
                                            <RowActions
                                                name={x.apiKey}
                                                actions={[
                                                    { label: x.replace, icon: KeyRoundIcon, onSelect: () => undefined },
                                                    {
                                                        label: x.removeKey,
                                                        icon: Trash2Icon,
                                                        destructive: true,
                                                        onSelect: () => undefined,
                                                    },
                                                ]}
                                            />
                                        </ItemActions>
                                    </Item>
                                ) : (
                                    <div className="flex gap-2">
                                        <Input id="api-key" type="password" autoComplete="off" className="font-mono" />
                                        <Button type="submit">{t.common.save}</Button>
                                    </div>
                                )}
                            </Field>
                        </FieldGroup>
                    </form>
                    <div className="flex flex-col gap-3">
                        <h3 id="groups" className="text-sm font-medium">
                            {x.groups}
                        </h3>
                        <div className="overflow-x-auto rounded-lg border">
                            <Table aria-labelledby="groups">
                                <TableHeader className="bg-muted">
                                    <TableRow>
                                        <TableHead scope="col">{x.group}</TableHead>
                                        <TableHead scope="col">{x.groupRole}</TableHead>
                                    </TableRow>
                                </TableHeader>
                                <TableBody>
                                    {congressus.groups.map((row) => (
                                        <TableRow key={row.group}>
                                            <TableHead scope="row" className="font-normal whitespace-normal">
                                                {row.group}
                                            </TableHead>
                                            <TableCell>
                                                <Select defaultValue={row.role} items={roles}>
                                                    <SelectTrigger
                                                        className="w-full min-w-36 sm:w-56"
                                                        aria-label={`${x.groupRole}: ${row.group}`}
                                                    >
                                                        <SelectValue />
                                                    </SelectTrigger>
                                                    <SelectContent>
                                                        {roles.map((role) => (
                                                            <SelectItem key={role.value} value={role.value}>
                                                                {role.label}
                                                            </SelectItem>
                                                        ))}
                                                    </SelectContent>
                                                </Select>
                                            </TableCell>
                                        </TableRow>
                                    ))}
                                </TableBody>
                            </Table>
                        </div>
                    </div>
                </CardContent>
            </Card>
            <Card>
                <CardHeader>
                    <CardTitle>{t.koppelingen.names.mollie}</CardTitle>
                    <CardDescription>{mollie.connected ? t.koppelingen.connected : x.mollieLine}</CardDescription>
                </CardHeader>
                <CardFooter>
                    <Button variant={mollie.connected ? 'outline' : 'default'}>
                        {mollie.connected ? t.koppelingen.manage : x.mollieConnect}
                    </Button>
                </CardFooter>
            </Card>
        </div>
    );
}

interface BestuurData {
    periods: { name: string; from: string; to: string | null; current: boolean; access?: string }[];
    checks: boolean[];
}

function Bestuur({ periods, checks }: BestuurData) {
    const t = useMessages();
    const b = t.bestuur;
    const { date } = useFormat();
    const former = periods.find((period) => period.access);

    return (
        <div className="flex flex-col gap-8">
            <section aria-labelledby="periods" className="flex flex-col gap-3">
                <div className="flex items-center justify-between gap-4">
                    <h3 id="periods" className="font-medium">
                        {b.periods}
                    </h3>
                    <Button variant="outline" size="sm">
                        <PlusIcon data-icon="inline-start" />
                        {b.newPeriod}
                    </Button>
                </div>
                <ItemGroup className="gap-2">
                    {periods.map((period) => (
                        <Item key={period.name} variant="outline" size="sm">
                            <ItemContent>
                                <ItemTitle>
                                    {period.name}
                                    {period.current && <Badge variant="secondary">{b.current}</Badge>}
                                </ItemTitle>
                                <ItemDescription className="tabular-nums">
                                    {date(period.from)} – {period.to ? date(period.to) : ''}
                                </ItemDescription>
                            </ItemContent>
                            {!period.current && (
                                <ItemActions>
                                    <RowActions
                                        name={period.name}
                                        actions={[{ label: b.handover, icon: FileTextIcon, onSelect: () => undefined }]}
                                    />
                                </ItemActions>
                            )}
                        </Item>
                    ))}
                </ItemGroup>
            </section>
            <section aria-labelledby="checklist" className="flex flex-col gap-3">
                <div className="flex items-center justify-between gap-4">
                    <h3 id="checklist" className="font-medium">
                        {b.checklist}
                    </h3>
                    <Button variant="outline" size="sm">
                        <PlusIcon data-icon="inline-start" />
                        {b.addItem}
                    </Button>
                </div>
                <FieldGroup className="gap-3">
                    {b.checks.map((label, index) => (
                        <Field key={label} orientation="horizontal">
                            <Checkbox id={`check-${index}`} defaultChecked={checks[index]} />
                            <FieldLabel htmlFor={`check-${index}`} className="font-normal">
                                {label}
                            </FieldLabel>
                        </Field>
                    ))}
                </FieldGroup>
            </section>
            {former?.access && (
                <section aria-labelledby="old-board" className="flex flex-col gap-3">
                    <h3 id="old-board" className="font-medium">
                        {b.oldBoard}
                    </h3>
                    <Item variant="outline">
                        <ItemContent>
                            <ItemTitle>{former.name}</ItemTitle>
                            <ItemDescription>
                                {b.until(date(former.access))} · {b.oldBoardLine}
                            </ItemDescription>
                        </ItemContent>
                        <ItemActions>
                            <RowActions
                                name={`${b.oldBoard}: ${former.name}`}
                                actions={[
                                    {
                                        label: b.revoke,
                                        icon: UserXIcon,
                                        destructive: true,
                                        onSelect: () => undefined,
                                    },
                                ]}
                            />
                        </ItemActions>
                    </Item>
                </section>
            )}
        </div>
    );
}

interface ExportData {
    export: { status: 'preparing'; boekjaar: string } | { status: 'ready'; boekjaar: string; date: string } | null;
    boekjaren: string[];
}

function ExportAndLeave({ export: current, boekjaren }: ExportData) {
    const t = useMessages();
    const x = t.exportExtra;
    const { date } = useFormat();

    return (
        <div className="grid gap-4">
            <Card>
                <CardHeader>
                    <CardTitle>{t.exportAndLeave.export}</CardTitle>
                    <CardDescription>{t.exportAndLeave.exportLine}</CardDescription>
                </CardHeader>
                <CardContent className="flex flex-col gap-4">
                    <BoekjaarSelect boekjaren={boekjaren} />
                    {current?.status === 'preparing' && (
                        <Item variant="muted" size="sm" role="status">
                            <ItemMedia>
                                <Spinner />
                            </ItemMedia>
                            <ItemContent>
                                <ItemTitle>{x.preparing}</ItemTitle>
                                <ItemDescription>{current.boekjaar}</ItemDescription>
                            </ItemContent>
                        </Item>
                    )}
                    {current?.status === 'ready' && (
                        <Item variant="outline" size="sm" role="status">
                            <ItemMedia>
                                <CheckIcon />
                            </ItemMedia>
                            <ItemContent>
                                <ItemTitle>
                                    {x.ready} · {current.boekjaar}
                                </ItemTitle>
                                <ItemDescription>{x.readyLine(date(current.date))}</ItemDescription>
                            </ItemContent>
                            <ItemActions>
                                <Button size="sm">
                                    <DownloadIcon data-icon="inline-start" />
                                    {x.download}
                                </Button>
                            </ItemActions>
                        </Item>
                    )}
                </CardContent>
                <CardFooter>
                    <Button disabled={current?.status === 'preparing'}>{t.exportAndLeave.exportButton}</Button>
                </CardFooter>
            </Card>
            <Card>
                <CardHeader>
                    <CardTitle>{t.exportAndLeave.leave}</CardTitle>
                    <CardDescription>{t.exportAndLeave.leaveLine}</CardDescription>
                </CardHeader>
                <CardContent>
                    <FieldGroup>
                        <DatePicker name="end" label={x.endDate} />
                        <Field orientation="horizontal">
                            <Checkbox id="bewaarplicht" />
                            <FieldLabel htmlFor="bewaarplicht" className="font-normal">
                                {x.confirmBewaarplicht}
                            </FieldLabel>
                        </Field>
                    </FieldGroup>
                </CardContent>
                <CardFooter>
                    <Button variant="destructive">{t.exportAndLeave.leaveButton}</Button>
                </CardFooter>
            </Card>
        </div>
    );
}
