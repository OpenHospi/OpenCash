// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, router, usePage } from '@inertiajs/react';
import { CheckIcon, TriangleAlertIcon } from 'lucide-react';
import { useState } from 'react';

import { DatePicker } from '@/components/DatePicker';
import { FormDialog } from '@/components/form-dialog';
import { type Numbered, NumberedSelect } from '@/components/numbered-select';

import { Hint, HintBadge } from '@/components/hint';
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
    AlertDialogTrigger,
} from '@/components/ui/alert-dialog';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from '@/components/ui/card';
import {
    Dialog,
    DialogContent,
    DialogDescription,
    DialogFooter,
    DialogHeader,
    DialogTitle,
    DialogTrigger,
} from '@/components/ui/dialog';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { Switch } from '@/components/ui/switch';
import { Textarea } from '@/components/ui/textarea';
import { useVerenigingSections } from '@/lib/settings-sections';
import { useFormat, useMessages, validationMessage } from '@/lang';
import { Form, useForm } from '@/lib/form';

/** The Mollie-saldo account beside Mollie's balance now. */
interface Balance {
    state: 'agrees' | 'differs' | 'unreachable';
    mollie?: number;
    ledger?: number;
    difference?: number;
}

interface Opening {
    state: 'proposed' | 'agrees' | 'unreachable';
    on?: string;
    mollie?: number;
    ledger?: number;
    difference?: number;
}

/** The day the pull reads from and the Mollie-saldo account, which change until something is booked. */
interface Start {
    proposed: string;
    on: string;
    /** Empty while the vereniging has no single Mollie-saldo account to take. */
    account: string | null;
    accounts: Numbered[];
    locked: boolean;
}

/** What the penningmeester may change or still chooses: the start, then the opening entry. */
interface Setup {
    start?: Start;
    opening?: Opening;
    ledgerAccounts?: Numbered[];
    /** The Mollie website profiles, to mark the one Congressus uses; only with a Congressus key. */
    profiles?: { id: string; name: string }[] | 'unreachable';
}

interface Props {
    congressus: {
        savedAt: string;
        syncOutcome: SyncOutcome | null;
        syncedAt: string | null;
        syncAttemptedAt: string | null;
        refused: { id: number | null; field: string }[];
        invoices: number;
    } | null;
    mollie: {
        organization: string;
        connectedAt: string;
        start: { on: string; account: string | null } | null;
        congressusProfile: string | null;
        balance: Balance | null;
        /** Who turned on booking the proposals without a click, and when; null while it is off. */
        automatic: { by: string; at: string; standsStill: boolean } | null;
    } | null;
    setup: Setup;
    mollieAvailable: boolean;
    ponto: Ponto | null;
    pontoAvailable: boolean;
    canEdit: boolean;
}

/** The Ponto organisation and the accounts in its scope; no token or full IBAN reaches the page. */
interface Ponto {
    organization: string;
    connectedAt: string;
    readAt: string | null;
    reauthorize: boolean;
    accounts: {
        id: number;
        label: string;
        currency: string;
        status: 'registered' | 'unregistered' | 'notEuro' | 'noIban';
        consentEndsAt: string | null;
        deprecated: boolean;
        startsOn: string | null;
    }[];
}

const SETTINGS = '/settings/koppelingen';
const MOLLIE = '/integrations/mollie';
const CONGRESSUS = '/integrations/congressus';
const PONTO = '/integrations/ponto';
const BANK_ACCOUNTS = '/settings/bankrekeningen';
const PONTO_PRICING = 'https://www.myponto.com/en/pricing';

type SyncOutcome = 'synced' | 'expired' | 'refused' | 'no_financial_module' | 'unreachable';

// The settings section Koppelingen: the vereniging's Congressus API key (docs/ARCHITECTURE.md 4.4)
// and its own Mollie account, connected through Mollie Connect (5.1). No key or token reaches the
// page. Only the penningmeester of an approved vereniging connects or disconnects.
export default function Koppelingen({
    congressus,
    mollie,
    setup,
    mollieAvailable,
    ponto,
    pontoAvailable,
    canEdit,
}: Props) {
    const t = useMessages();
    const k = t.koppelingen;
    const format = useFormat();
    const sections = useVerenigingSections();
    const flash = usePage().flash;
    const outcome = flash.mollie;
    const message = typeof outcome === 'string' ? k.outcomes[outcome] : undefined;
    const queued = flash.congressus === 'queued';

    return (
        <SettingsLayout title={t.settings.vereniging.title} sections={sections} current={SETTINGS}>
            {message && (
                <Alert variant={outcome === 'connected' ? 'default' : 'destructive'}>
                    <AlertDescription>{message}</AlertDescription>
                </Alert>
            )}
            {queued && (
                <Alert>
                    <AlertDescription>{k.syncQueued}</AlertDescription>
                </Alert>
            )}
            <CongressusCard congressus={congressus} canEdit={canEdit} />
            <Card>
                <CardHeader>
                    <CardTitle className="flex items-center gap-2">
                        {k.names.mollie}
                        {mollie && (
                            <Badge variant="secondary">
                                <CheckIcon />
                                {k.connected}
                            </Badge>
                        )}
                    </CardTitle>
                    <CardDescription>
                        {mollie
                            ? k.connectedTo(mollie.organization, format.date(mollie.connectedAt))
                            : mollieAvailable
                              ? k.mollieLine
                              : k.unavailable}
                    </CardDescription>
                </CardHeader>
                {mollie && (mollie.start || mollie.balance || setup.opening || setup.profiles) && (
                    <CardContent className="flex flex-col gap-6">
                        {mollie.start && (
                            <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
                                <p className="text-sm">
                                    {k.startChosen(format.date(mollie.start.on), mollie.start.account)}
                                </p>
                                {setup.start && !setup.start.locked && setup.start.account && (
                                    <StartDialog start={setup.start} label={k.startChange} />
                                )}
                            </div>
                        )}
                        {mollie.balance && <BalanceSection balance={mollie.balance} />}
                        {setup.start && !setup.start.account && (
                            <Alert>
                                <TriangleAlertIcon />
                                <AlertDescription className="flex flex-wrap items-center gap-x-4 gap-y-2">
                                    {k.saldoAccountMissing}
                                    <StartDialog start={setup.start} label={k.saldoAccountChoose} />
                                </AlertDescription>
                            </Alert>
                        )}
                        {setup.opening && <OpeningForm opening={setup.opening} accounts={setup.ledgerAccounts ?? []} />}
                        {setup.profiles && <ProfileForm profiles={setup.profiles} chosen={mollie.congressusProfile} />}
                        {mollie.start && <AutomaticSwitch automatic={mollie.automatic} canEdit={canEdit} />}
                    </CardContent>
                )}
                {canEdit && mollieAvailable && (
                    <CardFooter>
                        {mollie ? (
                            <AlertDialog>
                                <AlertDialogTrigger render={<Button variant="outline" />}>
                                    {k.disconnect}
                                </AlertDialogTrigger>
                                <AlertDialogContent>
                                    <AlertDialogHeader>
                                        <AlertDialogTitle>{k.disconnect}</AlertDialogTitle>
                                        <AlertDialogDescription>{k.disconnectConfirm}</AlertDialogDescription>
                                    </AlertDialogHeader>
                                    <AlertDialogFooter>
                                        <AlertDialogCancel>{t.common.cancel}</AlertDialogCancel>
                                        <AlertDialogAction
                                            onClick={() => router.delete(MOLLIE, { preserveScroll: true })}
                                        >
                                            {k.disconnect}
                                        </AlertDialogAction>
                                    </AlertDialogFooter>
                                </AlertDialogContent>
                            </AlertDialog>
                        ) : (
                            <Button onClick={() => router.post(MOLLIE)}>{k.mollieConnect}</Button>
                        )}
                    </CardFooter>
                )}
            </Card>
            <PontoCard ponto={ponto} available={pontoAvailable} canEdit={canEdit} />
        </SettingsLayout>
    );
}

/**
 * Books Mollie's proposals without a click; off by default, and only the penningmeester switches it.
 * A setting whose penningmeester lost the role stands still until a penningmeester turns it on.
 */
function AutomaticSwitch({
    automatic,
    canEdit,
}: {
    automatic: NonNullable<Props['mollie']>['automatic'];
    canEdit: boolean;
}) {
    const t = useMessages();
    const k = t.koppelingen;
    const format = useFormat();

    return (
        <div className="flex flex-col gap-4">
            {automatic?.standsStill && (
                <Alert>
                    <TriangleAlertIcon />
                    <AlertDescription>{k.automaticStill(automatic.by)}</AlertDescription>
                </Alert>
            )}
            <Field orientation="horizontal">
                <Switch
                    id="mollie-automatic"
                    checked={automatic !== null && !automatic.standsStill}
                    disabled={!canEdit}
                    onCheckedChange={(on) => router.post(`${MOLLIE}/automatic`, { on }, { preserveScroll: true })}
                />
                <div className="flex flex-col">
                    <div className="flex items-center gap-1">
                        <FieldLabel htmlFor="mollie-automatic" className="font-normal">
                            {k.automatic}
                        </FieldLabel>
                        <Hint text={k.automaticWhy} />
                    </div>
                    {automatic && !automatic.standsStill && (
                        <p className="text-sm text-muted-foreground">
                            {k.automaticOn(automatic.by, format.date(automatic.at))}
                        </p>
                    )}
                </div>
            </Field>
        </div>
    );
}

/** The bank accounts linked through Ponto Connect (docs/ARCHITECTURE.md 5.2). */
function PontoCard({ ponto, available, canEdit }: { ponto: Ponto | null; available: boolean; canEdit: boolean }) {
    const t = useMessages();
    const k = t.koppelingen;
    const p = k.ponto;
    const format = useFormat();
    const outcome = usePage().flash.ponto;
    const message = typeof outcome === 'string' ? p.outcomes[outcome] : undefined;

    return (
        <Card>
            <CardHeader>
                <CardTitle className="flex items-center gap-2">
                    {p.name}
                    {ponto && (
                        <Badge variant="secondary">
                            <CheckIcon />
                            {k.connected}
                        </Badge>
                    )}
                </CardTitle>
                <CardDescription>
                    {ponto
                        ? p.connectedTo(ponto.organization, format.date(ponto.connectedAt))
                        : available
                          ? p.line
                          : p.unavailable}
                </CardDescription>
            </CardHeader>
            <CardContent className="flex flex-col gap-4">
                {message && (
                    <Alert variant={outcome === 'connected' || outcome === 'reading' ? 'default' : 'destructive'}>
                        <AlertDescription>{message}</AlertDescription>
                    </Alert>
                )}
                {ponto?.reauthorize && (
                    <Alert variant="destructive">
                        <TriangleAlertIcon />
                        <AlertDescription>{p.reauthorize}</AlertDescription>
                    </Alert>
                )}
                {ponto?.readAt && (
                    <p className="text-sm text-muted-foreground">{p.readAt(format.dateTime(ponto.readAt))}</p>
                )}
                {ponto &&
                    (ponto.accounts.length === 0 ? (
                        <p className="text-sm">{p.noAccounts}</p>
                    ) : (
                        <ul aria-label={p.accounts} className="flex flex-col gap-2 text-sm">
                            {ponto.accounts.map((account) => (
                                <li key={account.id} className="flex flex-wrap items-center gap-2">
                                    <span className="font-mono tabular-nums">
                                        {p.referenceTypes[account.label] ?? account.label}
                                    </span>
                                    {account.status === 'registered' && account.startsOn && (
                                        <StartsOn account={account.id} startsOn={account.startsOn} canEdit={canEdit} />
                                    )}
                                    {account.status === 'unregistered' &&
                                        (canEdit ? (
                                            <Link className="underline underline-offset-4" href={BANK_ACCOUNTS}>
                                                {p.addAtBankAccounts}
                                            </Link>
                                        ) : (
                                            <span className="text-muted-foreground">{p.notAtBankAccounts}</span>
                                        ))}
                                    {account.status === 'notEuro' && (
                                        <HintBadge
                                            icon={TriangleAlertIcon}
                                            label={`${p.notEuro} (${account.currency})`}
                                            text={p.notEuroWhy}
                                        />
                                    )}
                                    {account.status === 'noIban' && (
                                        <HintBadge icon={TriangleAlertIcon} label={p.noIban} text={p.noIbanWhy} />
                                    )}
                                    {account.deprecated && <Badge variant="destructive">{p.deprecated}</Badge>}
                                    {account.consentEndsAt && (
                                        <span className="text-muted-foreground">
                                            {p.consentEnds(format.date(account.consentEndsAt))}
                                        </span>
                                    )}
                                </li>
                            ))}
                        </ul>
                    ))}
                {available && (
                    <p className="text-sm text-muted-foreground">
                        {p.pays}{' '}
                        <a
                            className="underline underline-offset-4"
                            href={PONTO_PRICING}
                            target="_blank"
                            rel="noreferrer"
                        >
                            {p.pricing}
                        </a>
                    </p>
                )}
            </CardContent>
            {canEdit && available && (
                <CardFooter>
                    {ponto ? (
                        <div className="flex flex-wrap gap-2">
                            {ponto.reauthorize ? (
                                <Button onClick={() => router.post(PONTO)}>{p.renew}</Button>
                            ) : (
                                <Button onClick={() => router.post(`${PONTO}/read`, {}, { preserveScroll: true })}>
                                    {p.refresh}
                                </Button>
                            )}
                            <AlertDialog>
                                <AlertDialogTrigger render={<Button variant="outline" />}>
                                    {k.disconnect}
                                </AlertDialogTrigger>
                                <AlertDialogContent>
                                    <AlertDialogHeader>
                                        <AlertDialogTitle>{k.disconnect}</AlertDialogTitle>
                                        <AlertDialogDescription>{p.disconnectConfirm}</AlertDialogDescription>
                                    </AlertDialogHeader>
                                    <AlertDialogFooter>
                                        <AlertDialogCancel>{t.common.cancel}</AlertDialogCancel>
                                        <AlertDialogAction
                                            onClick={() => router.delete(PONTO, { preserveScroll: true })}
                                        >
                                            {k.disconnect}
                                        </AlertDialogAction>
                                    </AlertDialogFooter>
                                </AlertDialogContent>
                            </AlertDialog>
                        </div>
                    ) : (
                        <Button onClick={() => router.post(PONTO)}>{p.connect}</Button>
                    )}
                </CardFooter>
            )}
        </Card>
    );
}

/** "Ingelezen vanaf" a day, which the penningmeester may move; never into a closed boekjaar. */
function StartsOn({ account, startsOn, canEdit }: { account: number; startsOn: string; canEdit: boolean }) {
    const t = useMessages();
    const p = t.koppelingen.ponto;
    const format = useFormat();
    const [open, setOpen] = useState(false);

    return (
        <span className="flex items-center gap-2 text-muted-foreground">
            {p.readFrom(format.date(startsOn))}
            {canEdit && (
                <Dialog open={open} onOpenChange={setOpen}>
                    <DialogTrigger render={<Button variant="link" size="sm" className="h-auto p-0" />}>
                        {p.change}
                    </DialogTrigger>
                    <DialogContent>
                        <DialogHeader>
                            <DialogTitle>{p.startTitle}</DialogTitle>
                            <DialogDescription>{p.startWhy}</DialogDescription>
                        </DialogHeader>
                        <Form
                            action={`${PONTO}/accounts/${account}/start`}
                            method="put"
                            options={{ preserveScroll: true }}
                            onSuccess={() => setOpen(false)}
                            className="flex flex-col gap-4"
                        >
                            {({ errors, processing }) => (
                                <>
                                    <DatePicker
                                        name="starts_on"
                                        label={p.readFromLabel}
                                        defaultValue={startsOn}
                                        error={errors.starts_on && validationMessage(t, errors.starts_on)}
                                    />
                                    <DialogFooter>
                                        <Button type="submit" disabled={processing}>
                                            {t.common.save}
                                        </Button>
                                    </DialogFooter>
                                </>
                            )}
                        </Form>
                    </DialogContent>
                </Dialog>
            )}
        </span>
    );
}

/** The Congressus API key: saved once and never shown again, replaced or removed. */
function CongressusCard({ congressus, canEdit }: { congressus: Props['congressus']; canEdit: boolean }) {
    const t = useMessages();
    const k = t.koppelingen;
    const format = useFormat();
    const error = usePage().props.errors.key;
    const [key, setKey] = useState('');

    return (
        <Card>
            <CardHeader>
                <CardTitle className="flex items-center gap-2">
                    {k.names.congressus}
                    {congressus && (
                        <Badge variant="secondary">
                            <CheckIcon />
                            {k.connected}
                        </Badge>
                    )}
                </CardTitle>
                <CardDescription>
                    {congressus ? k.congressusSaved(format.date(congressus.savedAt)) : k.congressusLine}
                </CardDescription>
            </CardHeader>
            {congressus && <SyncStatus congressus={congressus} />}
            {canEdit && (
                <>
                    <CardContent>
                        <form
                            id="congressus-key"
                            onSubmit={(event) => {
                                event.preventDefault();
                                router.post(CONGRESSUS, { key }, { preserveScroll: true, onSuccess: () => setKey('') });
                            }}
                        >
                            <Field data-invalid={error ? true : undefined} className="max-w-md">
                                <FieldLabel htmlFor="congressus-api-key">{k.congressusKey}</FieldLabel>
                                <Input
                                    id="congressus-api-key"
                                    type="password"
                                    value={key}
                                    autoComplete="off"
                                    spellCheck={false}
                                    aria-invalid={error ? true : undefined}
                                    onChange={(event) => setKey(event.currentTarget.value)}
                                />
                                <FieldError>{error && validationMessage(t, error)}</FieldError>
                            </Field>
                        </form>
                    </CardContent>
                    <CardFooter className="flex-wrap gap-2">
                        <Button type="submit" form="congressus-key">
                            {congressus ? k.congressusReplace : k.congressusSave}
                        </Button>
                        {congressus && (
                            <Button
                                variant="outline"
                                onClick={() => router.post(`${CONGRESSUS}/sync`, {}, { preserveScroll: true })}
                            >
                                {k.syncNow}
                            </Button>
                        )}
                        {congressus && (
                            <AlertDialog>
                                <AlertDialogTrigger render={<Button variant="outline" />}>
                                    {k.congressusRemove}
                                </AlertDialogTrigger>
                                <AlertDialogContent>
                                    <AlertDialogHeader>
                                        <AlertDialogTitle>{k.congressusRemove}</AlertDialogTitle>
                                        <AlertDialogDescription>{k.congressusRemoveConfirm}</AlertDialogDescription>
                                    </AlertDialogHeader>
                                    <AlertDialogFooter>
                                        <AlertDialogCancel>{t.common.cancel}</AlertDialogCancel>
                                        <AlertDialogAction
                                            onClick={() => router.delete(CONGRESSUS, { preserveScroll: true })}
                                        >
                                            {k.congressusRemove}
                                        </AlertDialogAction>
                                    </AlertDialogFooter>
                                </AlertDialogContent>
                            </AlertDialog>
                        )}
                    </CardFooter>
                </>
            )}
        </Card>
    );
}

/** How the last sale invoice sync ended, and the invoices it refused. */
function SyncStatus({ congressus }: { congressus: NonNullable<Props['congressus']> }) {
    const k = useMessages().koppelingen;
    const format = useFormat();
    const { syncOutcome, syncedAt, syncAttemptedAt, refused, invoices } = congressus;
    const lastRead = syncedAt ? k.syncRead(invoices, format.dateTime(syncedAt)) : undefined;

    return (
        <CardContent className="flex flex-col gap-3">
            {syncOutcome === null && <p className="text-sm text-muted-foreground">{k.syncNever}</p>}
            {lastRead && <p className="text-sm">{lastRead}</p>}
            {syncOutcome !== null && syncOutcome !== 'synced' && (
                <Alert variant="destructive">
                    <AlertDescription>
                        {k.syncOutcomes[syncOutcome]}
                        {syncAttemptedAt && ` ${k.syncAttempted(format.dateTime(syncAttemptedAt))}`}
                    </AlertDescription>
                </Alert>
            )}
            {refused.length > 0 && (
                <Alert variant="destructive">
                    <AlertDescription>
                        <p>{k.syncRefused(refused.length)}</p>
                        <ul className="list-disc pl-5">
                            {refused.map((one, index) => (
                                <li key={`${one.id ?? 'none'}-${one.field}-${index}`}>
                                    {k.syncRefusedInvoice(one.id, one.field)}
                                </li>
                            ))}
                        </ul>
                    </AlertDescription>
                </Alert>
            )}
        </CardContent>
    );
}

/** Marks the Mollie website profile Congressus takes its payments through, or none. */
function ProfileForm({
    profiles,
    chosen,
}: {
    profiles: { id: string; name: string }[] | 'unreachable';
    chosen: string | null;
}) {
    const t = useMessages();
    const k = t.koppelingen;

    if (profiles === 'unreachable') {
        return (
            <Alert>
                <TriangleAlertIcon />
                <AlertDescription>{k.profilesUnreachable}</AlertDescription>
            </Alert>
        );
    }
    return (
        <Form
            action={`${MOLLIE}/congressus`}
            method="post"
            options={{ preserveScroll: true }}
            className="flex flex-col gap-4"
        >
            {({ errors, processing }) => (
                <>
                    <Field data-invalid={errors.profile ? true : undefined}>
                        <FieldLabel htmlFor="mollie-congressus-profile">{k.congressusProfile}</FieldLabel>
                        <NativeSelect id="mollie-congressus-profile" name="profile" defaultValue={chosen ?? ''}>
                            <NativeSelectOption value="">{k.noCongressusProfile}</NativeSelectOption>
                            {profiles.map((profile) => (
                                <NativeSelectOption key={profile.id} value={profile.id}>
                                    {profile.name}
                                </NativeSelectOption>
                            ))}
                        </NativeSelect>
                        <FieldError>{errors.profile && validationMessage(t, errors.profile)}</FieldError>
                    </Field>
                    <Button type="submit" variant="outline" className="self-start" disabled={processing}>
                        {k.congressusProfileSave}
                    </Button>
                </>
            )}
        </Form>
    );
}

/** Chooses the day the pull starts and the Mollie-saldo account; a later day asks why. */
/** Changes the day the pull reads from and the Mollie-saldo account, in a dialog. */
function StartDialog({ start, label }: { start: Start; label: string }) {
    const t = useMessages();
    const k = t.koppelingen;
    const [open, setOpen] = useState(false);
    const form = useForm({ on: start.on, account: start.account ?? start.accounts[0]?.value ?? '', reason: '' });
    const error = (field: keyof typeof form.data) => form.errors[field] && validationMessage(t, form.errors[field]);

    return (
        <FormDialog
            open={open}
            onOpenChange={(next) => {
                setOpen(next);
                if (!next) form.reset();
            }}
            trigger={
                <Button variant="outline" size="sm">
                    {label}
                </Button>
            }
            title={k.start}
            submit={t.common.save}
            disabled={form.processing}
            onSubmit={() => form.post(`${MOLLIE}/start`, { preserveScroll: true, onSuccess: () => setOpen(false) })}
        >
            <DatePicker
                name="on"
                label={k.start}
                defaultValue={start.on}
                error={error('on')}
                onValue={(on) => form.setData('on', on)}
            />
            <NumberedSelect
                id="mollie-saldo"
                name="account"
                label={k.saldoAccount}
                items={start.accounts}
                defaultValue={form.data.account}
                onValue={(account) => form.setData('account', account)}
            />
            {error('account') && <FieldError>{error('account')}</FieldError>}
            {form.data.on > start.proposed && (
                <>
                    <Alert>
                        <TriangleAlertIcon />
                        <AlertDescription>{k.startLater}</AlertDescription>
                    </Alert>
                    <Field data-invalid={form.errors.reason ? true : undefined}>
                        <FieldLabel htmlFor="mollie-reason">{k.startReason}</FieldLabel>
                        <Textarea
                            id="mollie-reason"
                            name="reason"
                            required
                            value={form.data.reason}
                            onChange={(event) => form.setData('reason', event.target.value)}
                            aria-invalid={form.errors.reason ? true : undefined}
                        />
                        <FieldError>{error('reason')}</FieldError>
                    </Field>
                </>
            )}
        </FormDialog>
    );
}

/** Shows the Mollie-saldo account beside Mollie's balance now, and the difference. */
function BalanceSection({ balance }: { balance: Balance }) {
    const t = useMessages();
    const k = t.koppelingen;
    const { money, signed } = useFormat();

    if (balance.state === 'unreachable') {
        return (
            <Alert variant="destructive">
                <AlertDescription>{k.balanceUnreachable}</AlertDescription>
            </Alert>
        );
    }

    return (
        <section aria-labelledby="mollie-balance" className="flex flex-col gap-2">
            <h3 id="mollie-balance" className="font-medium">
                {k.balance}
            </h3>
            <dl className="grid max-w-sm grid-cols-[1fr_auto] gap-x-6 gap-y-1 text-sm">
                <dt>{k.openingMollie}</dt>
                <dd className="text-right tabular-nums">{money(balance.mollie ?? 0)}</dd>
                <dt>{k.openingLedger}</dt>
                <dd className="text-right tabular-nums">{money(balance.ledger ?? 0)}</dd>
                {balance.state === 'differs' && (
                    <>
                        <dt className="flex items-center gap-1 font-medium">
                            <TriangleAlertIcon aria-hidden className="size-4 text-destructive" />
                            {k.balanceDifference}
                        </dt>
                        <dd className="text-right font-medium tabular-nums">{signed(balance.difference ?? 0)}</dd>
                    </>
                )}
            </dl>
            {balance.state === 'agrees' && <p className="text-sm">{k.balanceAgrees}</p>}
        </section>
    );
}

/** Shows Mollie's balance at the start beside the books, and books the difference. */
function OpeningForm({ opening, accounts }: { opening: Opening; accounts: Numbered[] }) {
    const t = useMessages();
    const k = t.koppelingen;
    const { date, money } = useFormat();

    if (opening.state === 'unreachable') {
        return (
            <Alert variant="destructive">
                <AlertDescription>{k.openingUnreachable}</AlertDescription>
            </Alert>
        );
    }

    return (
        <section aria-labelledby="mollie-opening" className="flex flex-col gap-4">
            <div>
                <h3 id="mollie-opening" className="font-medium">
                    {k.opening}
                </h3>
                {opening.on && <p className="text-sm text-muted-foreground">{k.openingAt(date(opening.on))}</p>}
            </div>
            <dl className="grid max-w-sm grid-cols-[1fr_auto] gap-x-6 gap-y-1 text-sm">
                <dt>{k.openingMollie}</dt>
                <dd className="text-right tabular-nums">{money(opening.mollie ?? 0)}</dd>
                <dt>{k.openingLedger}</dt>
                <dd className="text-right tabular-nums">{money(opening.ledger ?? 0)}</dd>
                <dt className="font-medium">{k.openingDifference}</dt>
                <dd className="text-right font-medium tabular-nums">{money(opening.difference ?? 0)}</dd>
            </dl>
            {opening.state === 'agrees' ? (
                <p className="text-sm">{k.openingAgrees}</p>
            ) : (
                <Form
                    action={`${MOLLIE}/opening`}
                    method="post"
                    options={{ preserveScroll: true }}
                    className="flex flex-col gap-4"
                >
                    {({ errors, processing }) => (
                        <>
                            <NumberedSelect
                                id="mollie-opening-account"
                                name="account"
                                label={k.openingAgainst}
                                items={accounts}
                            />
                            {errors.account && <FieldError>{validationMessage(t, errors.account)}</FieldError>}
                            <Button type="submit" className="self-start" disabled={processing}>
                                {k.openingPost}
                            </Button>
                        </>
                    )}
                </Form>
            )}
        </section>
    );
}
