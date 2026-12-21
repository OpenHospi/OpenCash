// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, router, usePage } from '@inertiajs/react';
import {
    CheckIcon,
    CircleDashedIcon,
    CopyIcon,
    ExternalLinkIcon,
    PlusIcon,
    TriangleAlertIcon,
    UsersIcon,
} from 'lucide-react';
import { useId, useState } from 'react';

import { FormDialog } from '@/components/form-dialog';
import { Hint } from '@/components/hint';
import { SettingsLayout, SettingsSection } from '@/components/settings-layout';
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
import { Button, buttonVariants } from '@/components/ui/button';
import {
    Card,
    CardAction,
    CardContent,
    CardDescription,
    CardFooter,
    CardHeader,
    CardTitle,
} from '@/components/ui/card';
import {
    Field,
    FieldContent,
    FieldDescription,
    FieldError,
    FieldGroup,
    FieldLabel,
    FieldTitle,
} from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { InputGroup, InputGroupAddon, InputGroupButton, InputGroupInput } from '@/components/ui/input-group';
import { Item, ItemActions, ItemContent, ItemDescription, ItemGroup, ItemTitle } from '@/components/ui/item';
import { RadioGroup, RadioGroupItem } from '@/components/ui/radio-group';
import { Switch } from '@/components/ui/switch';
import { useMessages, validationMessage } from '@/lang';
import { useForm } from '@/lib/form';
import { useVerenigingSections } from '@/lib/settings-sections';
import { failureMessage, getPasskey, type PasskeyAnswer, type RequestOptions, usePasskeyCeremony } from '@/passkey';

type Provider = 'congressus' | 'microsoft' | 'google' | 'generic';
type Model = 'passkey' | Provider;

interface Issuer {
    provider: Provider;
    issuer: string;
    clientId: string;
    prefillIban: boolean;
    /** Whether the last sign-in through the issuer gave a refresh token; null before the first. */
    refreshTokens: boolean | null;
    /** Whether one sign-in through the issuer worked; before it, members do not see it. */
    confirmed: boolean;
    /** Whether the last sign-in vouched for the address; null before the first. */
    vouchesEmail: boolean | null;
}

interface Members {
    key: boolean;
    signIn: boolean;
    users: number;
}

interface Domain {
    id: number;
    domain: string;
    verified: boolean;
    recordName: string;
    recordValue: string;
    membersSignIn: boolean;
}

interface Props {
    issuer: Issuer | null;
    members: Members | null;
    domains: Domain[];
    redirectUri: string;
    canEdit: boolean;
    /** Whether the signed-in user signs in through the issuer already. */
    linked: boolean;
    /** The challenge of the fresh passkey sign-in a test asks before it links the user's account. */
    test: RequestOptions | null;
    /** Whether every role must sign in with a passkey that cannot be backed up. */
    hardwareKey: boolean;
    /** Only the penningmeester sets the hardware-key requirement. */
    canRequireHardwareKey: boolean;
}

const SETTINGS = '/settings/sign-in';
const MANUAL = 'https://docs.opencash.nl/handleiding/inloggen-via-je-vereniging';
const MODELS: Model[] = ['passkey', 'congressus', 'microsoft', 'google', 'generic'];

// The settings section Inloggen (docs/ARCHITECTURE.md 4.4): first how members sign in, then only the
// steps of that choice. A Congressus issuer admits the synced members; a generic one admits through
// a verified domain's switch, so only it has domains. The client secret never reaches the page.
export default function Inloggen({
    issuer,
    members,
    domains,
    redirectUri,
    canEdit,
    linked,
    test,
    hardwareKey,
    canRequireHardwareKey,
}: Props) {
    const t = useMessages();
    const l = t.inloggen;
    const sections = useVerenigingSections();
    const [model, setModel] = useState<Model>(issuer?.provider ?? 'passkey');
    const [editing, setEditing] = useState(false);

    return (
        <SettingsLayout title={t.settings.vereniging.title} sections={sections} current={SETTINGS}>
            {issuer ? (
                <SettingsSection id="inlogdienst" title={l.issuerSection}>
                    <Overview issuer={issuer} members={members} domains={domains}>
                        {canEdit && !editing && (
                            <Actions issuer={issuer} linked={linked} test={test} onChange={() => setEditing(true)} />
                        )}
                    </Overview>
                </SettingsSection>
            ) : canEdit ? (
                <SettingsSection id="model" title={l.model}>
                    <Choice model={model} onChange={setModel} />
                </SettingsSection>
            ) : (
                <p className="text-sm text-muted-foreground">{l.none}</p>
            )}
            {canEdit && model !== 'passkey' && (!issuer || editing) && (
                <SettingsSection
                    id="koppelen"
                    title={l.connect}
                    line={
                        <a
                            href={MANUAL}
                            target="_blank"
                            rel="noreferrer"
                            className="inline-flex items-center gap-1 underline underline-offset-4"
                        >
                            {l.manual}
                            <ExternalLinkIcon aria-hidden className="size-3.5" />
                        </a>
                    }
                >
                    <Connect
                        key={model}
                        provider={issuer?.provider ?? (model as Provider)}
                        issuer={issuer}
                        redirectUri={redirectUri}
                    />
                </SettingsSection>
            )}
            {issuer?.provider === 'congressus' && (
                <SettingsSection id="iban" title={l.prefillIban} hint={<Hint text={l.prefillIbanHint} />}>
                    <IbanPrefill on={issuer.prefillIban} canEdit={canEdit} />
                </SettingsSection>
            )}
            {issuer && issuer.provider !== 'congressus' && (
                <SettingsSection id="domeinen" title={l.domains} hint={<Hint text={l.domainHint} />}>
                    <Domains domains={domains} canEdit={canEdit} />
                </SettingsSection>
            )}
            <SettingsSection id="hardwaresleutel" title={l.hardwareKey} hint={<Hint text={l.hardwareKeyWhy} />}>
                <Card>
                    <CardContent>
                        <Field orientation="horizontal" className="justify-between">
                            <FieldLabel htmlFor="hardware-key" className="font-normal">
                                {l.hardwareKeyRequired}
                            </FieldLabel>
                            <Switch
                                id="hardware-key"
                                checked={hardwareKey}
                                disabled={!canRequireHardwareKey}
                                onCheckedChange={(on) =>
                                    router.put(`${SETTINGS}/hardware-key`, { on }, { preserveScroll: true })
                                }
                            />
                        </Field>
                    </CardContent>
                </Card>
            </SettingsSection>
        </SettingsLayout>
    );
}

function Choice({ model, onChange }: { model: Model; onChange: (model: Model) => void }) {
    const l = useMessages().inloggen;
    const id = useId();

    return (
        <RadioGroup
            aria-labelledby="model"
            value={model}
            onValueChange={(value) => onChange(value as Model)}
            className="grid gap-2 sm:grid-cols-2"
        >
            {MODELS.map((option) => (
                <FieldLabel key={option} htmlFor={`${id}-${option}`}>
                    <Field orientation="horizontal">
                        <FieldContent>
                            <FieldTitle>{l.models[option].title}</FieldTitle>
                            <p className="text-sm text-muted-foreground">{l.models[option].note}</p>
                        </FieldContent>
                        <RadioGroupItem value={option} id={`${id}-${option}`} />
                    </Field>
                </FieldLabel>
            ))}
        </RadioGroup>
    );
}

// The state at a glance: which issuer, whether a sign-in through it worked, and who signs in how.
function Overview({
    issuer,
    members,
    domains,
    children,
}: {
    issuer: Issuer;
    members: Members | null;
    domains: Domain[];
    /** The actions on the issuer, under its state. */
    children?: React.ReactNode;
}) {
    const l = useMessages().inloggen;
    const name = l.providers[issuer.provider];
    const open = domains.filter((domain) => domain.verified && domain.membersSignIn);
    const warning =
        issuer.vouchesEmail === false && open.length > 0
            ? issuer.provider === 'microsoft'
                ? l.noClaims.microsoft
                : l.noClaims.other
            : issuer.refreshTokens === false
              ? issuer.provider === 'congressus'
                  ? l.noRefreshTokenCongressus
                  : l.noRefreshToken
              : null;

    return (
        <Card size="sm">
            <CardHeader>
                <CardTitle>{name}</CardTitle>
                <CardDescription className="break-all">{issuer.issuer}</CardDescription>
                <CardAction>
                    {issuer.confirmed ? (
                        <Badge variant="secondary">
                            <CheckIcon />
                            {l.works}
                        </Badge>
                    ) : (
                        <span className="flex items-center gap-1">
                            <Badge variant="outline">
                                <CircleDashedIcon />
                                {l.untested}
                            </Badge>
                            <Hint text={l.untestedHint} />
                        </span>
                    )}
                </CardAction>
            </CardHeader>
            <CardContent className="flex flex-col gap-2">
                {warning && (
                    <Alert>
                        <TriangleAlertIcon />
                        <AlertDescription>{warning}</AlertDescription>
                    </Alert>
                )}
                <ItemGroup className="gap-2">
                    {members && (
                        <Item variant="muted" size="sm">
                            <ItemContent>
                                <ItemTitle>{l.members}</ItemTitle>
                                <ItemDescription>
                                    {members.key && members.signIn ? l.membersCount(members.users) : l.membersOff}
                                </ItemDescription>
                            </ItemContent>
                            <ItemActions>
                                <Link
                                    href="/settings/koppelingen/congressus"
                                    className={buttonVariants({ variant: 'outline', size: 'sm' })}
                                >
                                    {l.membersOpen}
                                </Link>
                            </ItemActions>
                        </Item>
                    )}
                    {open.map((domain) => (
                        <Item key={domain.id} variant="muted" size="sm">
                            <ItemContent>
                                <ItemTitle className="break-all">{l.everyoneAt(domain.domain)}</ItemTitle>
                                <ItemDescription>{l.everyoneIn}</ItemDescription>
                            </ItemContent>
                        </Item>
                    ))}
                    <Item variant="muted" size="sm">
                        <ItemContent>
                            <ItemTitle>{l.invited}</ItemTitle>
                            <ItemDescription>{l.invitedVia(name)}</ItemDescription>
                        </ItemContent>
                        <ItemActions>
                            <Link href="/settings/users" className={buttonVariants({ variant: 'ghost', size: 'sm' })}>
                                <UsersIcon data-icon="inline-start" />
                                {l.users}
                            </Link>
                        </ItemActions>
                    </Item>
                </ItemGroup>
            </CardContent>
            {children && <CardFooter className="border-t">{children}</CardFooter>}
        </Card>
    );
}

// The test signs the penningmeester in through the issuer: again, when their account is linked;
// otherwise after a fresh passkey sign-in, which links it (ASVS 5.0 7.5.1).
function useTest(linked: boolean, test: RequestOptions | null) {
    const { busy, failure, run } = usePasskeyCeremony();
    const [posting, setPosting] = useState(false);
    const send = (data: { confirmation?: PasskeyAnswer }, done: () => void) =>
        router.post(`${SETTINGS}/test`, data, { onFinish: done });

    function start() {
        if (linked || test === null) {
            setPosting(true);
            send({}, () => setPosting(false));
            return;
        }
        void run(
            (signal) => getPasskey(test, { signal }),
            (confirmation, done) => send({ confirmation }, done),
        );
    }

    return { run: start, busy: busy || posting, failure, available: linked || test !== null };
}

function Actions({
    issuer,
    linked,
    test,
    onChange,
}: {
    issuer: Issuer;
    linked: boolean;
    test: RequestOptions | null;
    onChange: () => void;
}) {
    const t = useMessages();
    const l = t.inloggen;
    const page = usePage();
    const tester = useTest(linked, test);
    const flash = page.flash.issuer;

    return (
        <div className="flex w-full flex-col gap-3">
            {page.flash.issuerLinked === true && (
                <Alert>
                    <CheckIcon />
                    <AlertDescription>{l.linked}</AlertDescription>
                </Alert>
            )}
            {(flash !== undefined || tester.failure) && (
                <Alert variant="destructive">
                    <TriangleAlertIcon />
                    <AlertDescription>
                        {flash === 'other_account'
                            ? t.signIn.issuer.other_account
                            : flash !== undefined || !tester.failure
                              ? t.signIn.issuer.refused
                              : failureMessage(t, tester.failure, t.passkey.cancelled)}
                    </AlertDescription>
                </Alert>
            )}
            <div className="flex flex-wrap gap-2">
                {tester.available && (
                    <Button
                        variant={issuer.confirmed ? 'outline' : 'default'}
                        disabled={tester.busy}
                        onClick={tester.run}
                    >
                        {l.test}
                    </Button>
                )}
                <Button variant="outline" onClick={onChange}>
                    {l.change}
                </Button>
                <Disconnect />
            </div>
        </div>
    );
}

function Connect({
    provider,
    issuer,
    redirectUri,
}: {
    provider: Provider;
    issuer: Issuer | null;
    redirectUri: string;
}) {
    const t = useMessages();
    const l = t.inloggen;
    const id = useId();
    const [copied, setCopied] = useState(false);
    const form = useForm({
        provider,
        address: issuer?.provider === provider && provider !== 'google' ? issuer.issuer : '',
        client_id: issuer?.provider === provider ? issuer.clientId : '',
        client_secret: '',
    });
    const error = (field: keyof typeof form.data) => form.errors[field] && validationMessage(t, form.errors[field]);
    const field = (
        name: 'address' | 'client_id' | 'client_secret',
        label: string,
        extra?: Partial<React.ComponentProps<typeof Input>>,
    ) => (
        <Field data-invalid={error(name) ? true : undefined}>
            <FieldLabel htmlFor={`${id}-${name}`}>{label}</FieldLabel>
            <Input
                id={`${id}-${name}`}
                value={form.data[name]}
                autoComplete="off"
                aria-invalid={error(name) ? true : undefined}
                onChange={(event) => form.setData(name, event.currentTarget.value)}
                {...extra}
            />
            <FieldError>{error(name)}</FieldError>
        </Field>
    );

    return (
        <Card>
            <CardContent>
                <form
                    onSubmit={(event) => {
                        event.preventDefault();
                        form.put(`${SETTINGS}/issuer`, {
                            preserveScroll: true,
                            onSuccess: () => form.reset('client_secret'),
                        });
                    }}
                >
                    <ol className="flex flex-col gap-5">
                        <Step n={1} title={l.stepApp[provider]}>
                            <Field>
                                <div className="flex items-center gap-1">
                                    <FieldLabel htmlFor={`${id}-redirect`}>{l.redirectUri}</FieldLabel>
                                    <Hint text={l.redirectUriHint} />
                                </div>
                                <InputGroup>
                                    <InputGroupInput
                                        id={`${id}-redirect`}
                                        readOnly
                                        className="font-mono"
                                        value={redirectUri}
                                    />
                                    <InputGroupAddon align="inline-end">
                                        <InputGroupButton
                                            aria-label={l.copy}
                                            size="icon-xs"
                                            onClick={() =>
                                                void navigator.clipboard
                                                    .writeText(redirectUri)
                                                    .then(() => setCopied(true))
                                            }
                                        >
                                            {copied ? <CheckIcon /> : <CopyIcon />}
                                        </InputGroupButton>
                                    </InputGroupAddon>
                                </InputGroup>
                            </Field>
                            {provider === 'congressus' && (
                                <p className="text-sm text-muted-foreground">{l.congressusRefresh}</p>
                            )}
                        </Step>
                        <Step n={2} title={l.stepDetails}>
                            <FieldGroup>
                                {provider !== 'google' &&
                                    field('address', l.address[provider], {
                                        required: true,
                                        inputMode: provider === 'microsoft' ? 'text' : 'url',
                                        placeholder:
                                            provider === 'congressus'
                                                ? 'www.vereniging.nl'
                                                : provider === 'microsoft'
                                                  ? 'vereniging.nl'
                                                  : 'https://login.vereniging.nl',
                                    })}
                                {field('client_id', l.clientId, { required: true })}
                                {field('client_secret', l.clientSecret, {
                                    type: 'password',
                                    required: issuer === null,
                                    autoComplete: 'new-password',
                                    placeholder: issuer ? l.secretStored : undefined,
                                })}
                            </FieldGroup>
                        </Step>
                        <Step n={3} title={l.stepTest}>
                            <Button type="submit" className="self-start" disabled={form.processing}>
                                {l.save}
                            </Button>
                        </Step>
                    </ol>
                </form>
            </CardContent>
        </Card>
    );
}

function Step({ n, title, children }: { n: number; title: string; children: React.ReactNode }) {
    return (
        <li className="flex gap-3">
            <span
                aria-hidden
                className="flex size-6 shrink-0 items-center justify-center rounded-full border text-xs font-medium text-muted-foreground"
            >
                {n}
            </span>
            <div className="flex min-w-0 flex-1 flex-col gap-3">
                <p className="text-sm">{title}</p>
                {children}
            </div>
        </li>
    );
}

// Congressus's `bank` scope gives the member's IBAN at sign-in, which fills the declaratie form; the
// vereniging allows the scope in its Congressus app first (kennisbank 2637210).
function IbanPrefill({ on, canEdit }: { on: boolean; canEdit: boolean }) {
    const l = useMessages().inloggen;
    const id = useId();

    return (
        <Card>
            <CardContent>
                <Field orientation="horizontal" className="justify-between">
                    <FieldContent>
                        <FieldLabel htmlFor={id} className="font-normal">
                            {l.prefillIbanOn}
                        </FieldLabel>
                        <FieldDescription>{l.prefillIbanStep}</FieldDescription>
                    </FieldContent>
                    <Switch
                        id={id}
                        checked={on}
                        disabled={!canEdit}
                        onCheckedChange={(checked) =>
                            router.put(`${SETTINGS}/iban-prefill`, { on: checked }, { preserveScroll: true })
                        }
                    />
                </Field>
            </CardContent>
        </Card>
    );
}

function Disconnect() {
    const t = useMessages();
    const l = t.inloggen;

    return (
        <AlertDialog>
            <AlertDialogTrigger render={<Button type="button" variant="outline" />}>{l.disconnect}</AlertDialogTrigger>
            <AlertDialogContent>
                <AlertDialogHeader>
                    <AlertDialogTitle>{l.disconnect}</AlertDialogTitle>
                    <AlertDialogDescription>{l.disconnectConfirm}</AlertDialogDescription>
                </AlertDialogHeader>
                <AlertDialogFooter>
                    <AlertDialogCancel>{t.common.cancel}</AlertDialogCancel>
                    <AlertDialogAction
                        variant="destructive"
                        onClick={() => router.delete(`${SETTINGS}/issuer`, { preserveScroll: true })}
                    >
                        {l.disconnect}
                    </AlertDialogAction>
                </AlertDialogFooter>
            </AlertDialogContent>
        </AlertDialog>
    );
}

function Domains({ domains, canEdit }: { domains: Domain[]; canEdit: boolean }) {
    const t = useMessages();
    const l = t.inloggen;
    const [checking, setChecking] = useState<number | null>(null);
    const [failed, setFailed] = useState<Record<number, string>>({});

    return (
        <div className="flex flex-col gap-3">
            {domains.length > 0 && (
                <ItemGroup className="gap-2">
                    {domains.map((domain) => (
                        <Item key={domain.id} variant="outline" size="sm" className="flex-wrap">
                            <ItemContent className="min-w-0">
                                <ItemTitle className="break-all">{domain.domain}</ItemTitle>
                                {!domain.verified && canEdit && (
                                    <ItemDescription className="line-clamp-none">
                                        {l.record}
                                        <code className="mt-1 block font-mono text-xs break-all text-foreground">
                                            {domain.recordName} TXT &quot;{domain.recordValue}&quot;
                                        </code>
                                        {failed[domain.id] && (
                                            <span role="alert" className="mt-1 block text-destructive">
                                                {validationMessage(t, failed[domain.id])}
                                            </span>
                                        )}
                                    </ItemDescription>
                                )}
                            </ItemContent>
                            <ItemActions className="flex-wrap">
                                <Badge variant={domain.verified ? 'secondary' : 'outline'}>
                                    {domain.verified ? <CheckIcon /> : <CircleDashedIcon />}
                                    {domain.verified ? l.verified : l.unverified}
                                </Badge>
                                {canEdit && !domain.verified && (
                                    <Button
                                        size="sm"
                                        variant="outline"
                                        disabled={checking === domain.id}
                                        onClick={() => {
                                            setChecking(domain.id);
                                            router.put(
                                                `${SETTINGS}/domains/${domain.id}`,
                                                {},
                                                {
                                                    preserveScroll: true,
                                                    onError: (errors) =>
                                                        setFailed((all) => ({
                                                            ...all,
                                                            [domain.id]: errors.domain ?? '',
                                                        })),
                                                    onSuccess: () => setFailed((all) => ({ ...all, [domain.id]: '' })),
                                                    onFinish: () => setChecking(null),
                                                },
                                            );
                                        }}
                                    >
                                        {l.check}
                                    </Button>
                                )}
                                {canEdit && (
                                    <Button
                                        size="sm"
                                        variant="ghost"
                                        onClick={() =>
                                            router.delete(`${SETTINGS}/domains/${domain.id}`, { preserveScroll: true })
                                        }
                                    >
                                        {t.common.remove}
                                    </Button>
                                )}
                            </ItemActions>
                            {domain.verified && <DomainMembers domain={domain} canEdit={canEdit} />}
                        </Item>
                    ))}
                </ItemGroup>
            )}
            {canEdit && <AddDomain />}
        </div>
    );
}

// The issuer vouches for its accounts at a proven domain (`email_verified`, Google's `hd` or Entra's
// `xms_edov`); with this on they sign in without an invitation (#995).
function DomainMembers({ domain, canEdit }: { domain: Domain; canEdit: boolean }) {
    const l = useMessages().inloggen;
    const id = useId();

    return (
        <div className="flex basis-full items-center gap-3">
            <Switch
                checked={domain.membersSignIn}
                disabled={!canEdit}
                aria-labelledby={id}
                onCheckedChange={(checked) =>
                    router.put(
                        `${SETTINGS}/domains/${domain.id}/members`,
                        { sign_in: checked },
                        { preserveScroll: true },
                    )
                }
            />
            <span id={id} className="text-sm">
                {l.domainMembers(domain.domain)}
            </span>
            <Hint text={l.domainMembersHint} />
        </div>
    );
}

function AddDomain() {
    const t = useMessages();
    const l = t.inloggen;
    const id = useId();
    const [open, setOpen] = useState(false);
    const form = useForm({ domain: '' });
    const error = form.errors.domain && validationMessage(t, form.errors.domain);

    return (
        <FormDialog
            open={open}
            onOpenChange={(next) => {
                setOpen(next);
                if (!next) form.reset();
            }}
            trigger={
                <Button variant="outline" className="self-start">
                    <PlusIcon data-icon="inline-start" />
                    {l.addDomain}
                </Button>
            }
            title={l.addDomain}
            submit={l.addDomain}
            onSubmit={() => form.post(`${SETTINGS}/domains`, { preserveScroll: true, onSuccess: () => setOpen(false) })}
        >
            <Field data-invalid={error ? true : undefined}>
                <FieldLabel htmlFor={`${id}-domain`}>{l.domainLabel}</FieldLabel>
                <Input
                    id={`${id}-domain`}
                    value={form.data.domain}
                    required
                    autoComplete="off"
                    placeholder="vereniging.nl"
                    aria-invalid={error ? true : undefined}
                    onChange={(event) => form.setData('domain', event.currentTarget.value)}
                />
                <FieldError>{error}</FieldError>
            </Field>
        </FormDialog>
    );
}
