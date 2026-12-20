// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router } from '@inertiajs/react';
import { CheckIcon, PlusIcon, TriangleAlertIcon } from 'lucide-react';
import { useId, useState } from 'react';

import { FormDialog } from '@/components/form-dialog';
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
    AlertDialogTrigger,
} from '@/components/ui/alert-dialog';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Field, FieldError, FieldGroup, FieldLabel, FieldLegend, FieldSet } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Item, ItemActions, ItemContent, ItemDescription, ItemGroup, ItemTitle } from '@/components/ui/item';
import { RadioGroup, RadioGroupItem } from '@/components/ui/radio-group';
import { Switch } from '@/components/ui/switch';
import { Hint } from '@/components/hint';
import { useVerenigingSections } from '@/lib/settings-sections';
import { useMessages, validationMessage } from '@/lang';
import { useForm } from '@/lib/form';

type Kind = 'congressus' | 'generic';

interface Issuer {
    kind: Kind;
    issuer: string;
    clientId: string;
    prefillIban: boolean;
    /** Whether the last sign-in through the issuer gave a refresh token; null before the first. */
    refreshTokens: boolean | null;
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
    domains: Domain[];
    redirectUri: string;
    canEdit: boolean;
}

const SETTINGS = '/settings/sign-in';

// The settings section Inloggen: the vereniging's OpenID Connect issuer (Congressus or another) and
// the mail domains that route to it once a DNS TXT record proves them (docs/ARCHITECTURE.md 4.4).
// The client secret is write-only: the page never receives it. Only the penningmeester changes this.
export default function Inloggen({ issuer, domains, redirectUri, canEdit }: Props) {
    const t = useMessages();
    const sections = useVerenigingSections();

    return (
        <SettingsLayout title={t.settings.vereniging.title} sections={sections} current={SETTINGS}>
            <IssuerForm issuer={issuer} redirectUri={redirectUri} canEdit={canEdit} />
            {issuer?.kind === 'congressus' && <IbanPrefill on={issuer.prefillIban} canEdit={canEdit} />}
            <Domains domains={domains} canEdit={canEdit} admits={issuer?.kind === 'generic'} />
        </SettingsLayout>
    );
}

function IssuerForm({ issuer, redirectUri, canEdit }: Omit<Props, 'domains'>) {
    const t = useMessages();
    const l = t.inloggen;
    const id = useId();
    const form = useForm({
        kind: issuer?.kind ?? ('congressus' as Kind),
        address: issuer?.issuer ?? '',
        client_id: issuer?.clientId ?? '',
        client_secret: '',
    });
    const error = (field: keyof typeof form.data) => form.errors[field] && validationMessage(t, form.errors[field]);

    return (
        <section aria-labelledby={`${id}-title`} className="flex flex-col gap-4">
            <div className="flex items-center gap-2">
                <h3 id={`${id}-title`} className="font-medium">
                    {l.issuerHeading}
                </h3>
                {issuer && (
                    <Badge variant="secondary">
                        <CheckIcon />
                        {l.connected}
                    </Badge>
                )}
            </div>
            {!canEdit && !issuer && <p className="text-sm text-muted-foreground">{l.none}</p>}
            {issuer?.refreshTokens === false && (
                <Alert>
                    <TriangleAlertIcon />
                    <AlertDescription>
                        {issuer.kind === 'congressus' ? l.noRefreshTokenCongressus : l.noRefreshToken}
                    </AlertDescription>
                </Alert>
            )}
            <form
                onSubmit={(event) => {
                    event.preventDefault();
                    form.put(`${SETTINGS}/issuer`, {
                        preserveScroll: true,
                        onSuccess: () => form.reset('client_secret'),
                    });
                }}
            >
                <FieldGroup>
                    <FieldSet>
                        <FieldLegend variant="label">{l.kind}</FieldLegend>
                        <RadioGroup
                            value={form.data.kind}
                            disabled={!canEdit}
                            onValueChange={(value) => form.setData('kind', value as Kind)}
                        >
                            {(['congressus', 'generic'] as const).map((kind) => (
                                <Field key={kind} orientation="horizontal">
                                    <RadioGroupItem value={kind} id={`${id}-${kind}`} />
                                    <FieldLabel htmlFor={`${id}-${kind}`} className="font-normal">
                                        {l.kinds[kind]}
                                    </FieldLabel>
                                </Field>
                            ))}
                        </RadioGroup>
                        {form.data.kind === 'congressus' && (
                            <p className="text-sm text-muted-foreground">{l.congressusRefresh}</p>
                        )}
                    </FieldSet>
                    <Field data-invalid={error('address') ? true : undefined}>
                        <div className="flex items-center gap-1">
                            <FieldLabel htmlFor={`${id}-address`}>{l.address}</FieldLabel>
                            <Hint text={l.addressHint} />
                        </div>
                        <Input
                            id={`${id}-address`}
                            value={form.data.address}
                            required
                            readOnly={!canEdit}
                            inputMode="url"
                            autoComplete="off"
                            placeholder="https://www.vereniging.nl"
                            aria-invalid={error('address') ? true : undefined}
                            onChange={(event) => form.setData('address', event.currentTarget.value)}
                        />
                        <FieldError>{error('address')}</FieldError>
                    </Field>
                    <Field>
                        <div className="flex items-center gap-1">
                            <FieldLabel htmlFor={`${id}-redirect`}>{l.redirectUri}</FieldLabel>
                            <Hint text={l.redirectUriHint} />
                        </div>
                        <Input id={`${id}-redirect`} value={redirectUri} readOnly className="font-mono" />
                    </Field>
                    {canEdit && (
                        <>
                            <Field data-invalid={error('client_id') ? true : undefined}>
                                <FieldLabel htmlFor={`${id}-client`}>{l.clientId}</FieldLabel>
                                <Input
                                    id={`${id}-client`}
                                    value={form.data.client_id}
                                    required
                                    autoComplete="off"
                                    aria-invalid={error('client_id') ? true : undefined}
                                    onChange={(event) => form.setData('client_id', event.currentTarget.value)}
                                />
                                <FieldError>{error('client_id')}</FieldError>
                            </Field>
                            <Field data-invalid={error('client_secret') ? true : undefined}>
                                <FieldLabel htmlFor={`${id}-secret`}>{l.clientSecret}</FieldLabel>
                                <Input
                                    id={`${id}-secret`}
                                    type="password"
                                    value={form.data.client_secret}
                                    required={!issuer}
                                    autoComplete="new-password"
                                    placeholder={issuer ? l.secretStored : undefined}
                                    aria-invalid={error('client_secret') ? true : undefined}
                                    onChange={(event) => form.setData('client_secret', event.currentTarget.value)}
                                />
                                <FieldError>{error('client_secret')}</FieldError>
                            </Field>
                            <div className="flex flex-wrap gap-2">
                                <Button type="submit" disabled={form.processing}>
                                    {t.common.save}
                                </Button>
                                {issuer && <Disconnect />}
                            </div>
                        </>
                    )}
                </FieldGroup>
            </form>
        </section>
    );
}

// Congressus's `bank` scope gives the member's IBAN at sign-in, which fills the declaratie form; the
// vereniging allows the scope in its Congressus app first (kennisbank 2637210).
function IbanPrefill({ on, canEdit }: { on: boolean; canEdit: boolean }) {
    const l = useMessages().inloggen;
    const id = useId();

    return (
        <div className="flex flex-col gap-1">
            <div className="flex items-center gap-3">
                <Switch
                    checked={on}
                    disabled={!canEdit}
                    aria-labelledby={id}
                    aria-describedby={`${id}-step`}
                    onCheckedChange={(checked) =>
                        router.put(`${SETTINGS}/iban-prefill`, { on: checked }, { preserveScroll: true })
                    }
                />
                <h3 id={id} className="font-medium">
                    {l.prefillIban}
                </h3>
                <Hint text={l.prefillIbanHint} />
            </div>
            <p id={`${id}-step`} className="text-sm text-muted-foreground">
                {l.prefillIbanStep}
            </p>
        </div>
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

function Domains({ domains, canEdit, admits }: { domains: Domain[]; canEdit: boolean; admits: boolean }) {
    const t = useMessages();
    const l = t.inloggen;
    const id = useId();
    const [checking, setChecking] = useState<number | null>(null);
    const [failed, setFailed] = useState<Record<number, string>>({});

    return (
        <section aria-labelledby={`${id}-title`} className="flex flex-col gap-4">
            <div className="flex items-center gap-1">
                <h3 id={`${id}-title`} className="font-medium">
                    {l.domains}
                </h3>
                <Hint text={l.domainHint} />
            </div>
            {domains.length > 0 && (
                <ItemGroup className="gap-2">
                    {domains.map((domain) => (
                        <Item key={domain.id} variant="outline" size="sm" className="flex-wrap">
                            <ItemContent className="min-w-0">
                                <ItemTitle className="break-all">{domain.domain}</ItemTitle>
                                {!domain.verified && canEdit && (
                                    <ItemDescription className="line-clamp-none">
                                        {l.record}
                                        <code className="mt-1 block break-all font-mono text-xs text-foreground">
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
                                    {domain.verified ? <CheckIcon /> : <TriangleAlertIcon />}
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
                            {domain.verified && admits && <DomainMembers domain={domain} canEdit={canEdit} />}
                        </Item>
                    ))}
                </ItemGroup>
            )}
            {canEdit && <AddDomain />}
        </section>
    );
}

// A Google Workspace or Entra ID issuer vouches for its accounts at a proven domain (`email_verified`,
// `hd` or `xms_edov`); with this on they sign in without an invitation (#995).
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
