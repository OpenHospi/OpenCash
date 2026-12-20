// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, router, usePage } from '@inertiajs/react';
import { CheckIcon, ChevronRightIcon, TriangleAlertIcon } from 'lucide-react';
import { type ReactElement, type ReactNode, useState } from 'react';

import { FormDialog } from '@/components/form-dialog';
import { Hint } from '@/components/hint';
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
import { Card, CardAction, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, FieldDescription, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { useMessages, validationMessage } from '@/lang';
import { type Messages } from '@/lang/nl';
import { useVerenigingSections } from '@/lib/settings-sections';

export const KOPPELINGEN = '/settings/koppelingen';

/** An integration as `src/integrations.rs` lists it and the handler states it. */
export interface Integration {
    slug: 'mollie' | 'ponto' | 'congressus' | 'recommand' | 'mcp';
    connect: 'redirect' | 'apiKey' | 'switch';
    /** Where Koppelen posts: the start of the provider's consent, the API key, or the switch. */
    action: string;
    status: 'notConnected' | 'connected' | 'attention';
    /** Whether this server has the integration set up; without it there is nothing to connect. */
    available: boolean;
    /** Whether the vereniging may connect it: Peppol needs a KvK number or btw-id. */
    eligible: boolean;
}

/** An integration on the catalogue, with its group and its page. */
export interface CatalogueEntry extends Integration {
    kind: 'betalingen' | 'bank' | 'leden' | 'facturen' | 'assistenten';
    href: string;
}

/** A card of the catalogue: the name, one line, the status and a link to the page, or Koppelen. */
export function IntegrationCard({ integration, canEdit }: { integration: CatalogueEntry; canEdit: boolean }) {
    const k = useMessages().koppelingen;
    const connected = integration.status !== 'notConnected';

    return (
        <Card size="sm" className="relative">
            <CardHeader>
                <CardTitle>
                    {/* The link covers the card, so the whole card opens the page. */}
                    <Link href={integration.href} className="after:absolute after:inset-0 hover:underline">
                        {k.names[integration.slug]}
                    </Link>
                </CardTitle>
                <CardDescription>{describe(k, integration, connected)}</CardDescription>
                <CardAction className="relative flex items-center gap-2">
                    {connected || integration.connect === 'switch' ? (
                        <>
                            <StatusBadge integration={integration} />
                            <ChevronRightIcon aria-hidden className="size-4 text-muted-foreground" />
                        </>
                    ) : (
                        canEdit &&
                        integration.available &&
                        integration.eligible && <Connect integration={integration} size="sm" />
                    )}
                </CardAction>
            </CardHeader>
        </Card>
    );
}

/** The line under the name: what the integration does, or why it cannot be connected here. */
function describe(k: Messages['koppelingen'], integration: Integration, connected: boolean): string {
    if (connected) {
        return k.lines[integration.slug];
    }
    if (!integration.available) {
        return k.unavailable;
    }
    return integration.eligible ? k.lines[integration.slug] : k.ineligible;
}

/** Gekoppeld, or Actie nodig while a connected integration waits on the penningmeester; Aan or Uit for a switch. */
export function StatusBadge({ integration: { status, connect } }: { integration: Integration }) {
    const k = useMessages().koppelingen;

    if (connect === 'switch') {
        return status === 'connected' ? (
            <Badge variant="secondary">
                <CheckIcon />
                {k.mcp.on}
            </Badge>
        ) : (
            <Badge variant="outline">{k.mcp.isOff}</Badge>
        );
    }

    if (status === 'attention') {
        return (
            <Badge variant="destructive">
                <TriangleAlertIcon />
                {k.attention}
            </Badge>
        );
    }
    return status === 'connected' ? (
        <Badge variant="secondary">
            <CheckIcon />
            {k.connected}
        </Badge>
    ) : (
        <Badge variant="outline">{k.notConnected}</Badge>
    );
}

/** Koppelen: to the provider's consent, or a dialog that takes the API key. */
export function Connect({
    integration,
    label,
    size,
    variant,
}: {
    integration: Integration;
    /** Koppelen, or another word where the integration is connected already, such as Vervangen. */
    label?: string;
    size?: 'sm' | 'default';
    variant?: 'default' | 'outline';
}) {
    const k = useMessages().koppelingen;

    return integration.connect === 'redirect' ? (
        <Button size={size} variant={variant} onClick={() => router.post(integration.action)}>
            {label ?? k.connect}
        </Button>
    ) : (
        <ApiKeyDialog
            integration={integration}
            trigger={
                <Button size={size} variant={variant}>
                    {label ?? k.connect}
                </Button>
            }
        />
    );
}

/** Takes an API key and saves it; the key is never shown again. */
function ApiKeyDialog({ integration, trigger }: { integration: Integration; trigger: ReactElement }) {
    const t = useMessages();
    const k = t.koppelingen;
    const [open, setOpen] = useState(false);
    const [key, setKey] = useState('');
    const [error, setError] = useState<string>();
    const [busy, setBusy] = useState(false);
    const name = k.names[integration.slug];

    return (
        <FormDialog
            trigger={trigger}
            open={open}
            onOpenChange={(next) => {
                setOpen(next);
                setKey('');
                setError(undefined);
            }}
            title={k.connectTo(name)}
            submit={t.common.save}
            disabled={busy}
            onSubmit={() =>
                router.post(
                    integration.action,
                    { key },
                    {
                        onStart: () => setBusy(true),
                        onFinish: () => setBusy(false),
                        onSuccess: () => setOpen(false),
                        onError: (errors) => setError(errors.key),
                    },
                )
            }
        >
            <Field data-invalid={error ? true : undefined}>
                <div className="flex items-center gap-1">
                    <FieldLabel htmlFor="integration-api-key">{k.apiKey}</FieldLabel>
                    <Hint text={k.apiKeyHelp.rights} />
                </div>
                <Input
                    id="integration-api-key"
                    type="password"
                    required
                    autoComplete="off"
                    spellCheck={false}
                    value={key}
                    aria-invalid={error ? true : undefined}
                    onChange={(event) => setKey(event.currentTarget.value)}
                />
                <FieldDescription>
                    <a
                        className="underline underline-offset-4"
                        href={k.apiKeyHelp.href}
                        target="_blank"
                        rel="noreferrer"
                    >
                        {k.apiKeyHelp.label}
                    </a>
                </FieldDescription>
                <FieldError>{error && validationMessage(t, error)}</FieldError>
            </Field>
        </FormDialog>
    );
}

/** Ontkoppelen, after a confirmation that says what stops and what stays. */
export function Disconnect({ action, confirm }: { action: string; confirm: string }) {
    const t = useMessages();
    const k = t.koppelingen;

    return (
        <AlertDialog>
            <AlertDialogTrigger render={<Button variant="outline" />}>{k.disconnect}</AlertDialogTrigger>
            <AlertDialogContent>
                <AlertDialogHeader>
                    <AlertDialogTitle>{k.disconnect}</AlertDialogTitle>
                    <AlertDialogDescription>{confirm}</AlertDialogDescription>
                </AlertDialogHeader>
                <AlertDialogFooter>
                    <AlertDialogCancel>{t.common.cancel}</AlertDialogCancel>
                    <AlertDialogAction onClick={() => router.delete(action, { preserveScroll: true })}>
                        {k.disconnect}
                    </AlertDialogAction>
                </AlertDialogFooter>
            </AlertDialogContent>
        </AlertDialog>
    );
}

/**
 * The page of one integration under Koppelingen: its name and status, one line, and its settings;
 * Koppelen in place of the settings while it is not connected.
 */
export function IntegrationPage({
    integration,
    canEdit,
    line,
    actions,
    children,
}: {
    integration: Integration;
    canEdit: boolean;
    /** What the connection is, such as the organisation and since when; the catalogue line without one. */
    line?: string;
    /** The buttons of a connected integration, Ontkoppelen last. */
    actions?: ReactNode;
    children?: ReactNode;
}) {
    const t = useMessages();
    const k = t.koppelingen;
    const sections = useVerenigingSections();
    const flash = usePage().flash[integration.slug];
    const outcome = typeof flash === 'string' ? k.outcomes[integration.slug][flash] : undefined;
    const connected = integration.status !== 'notConnected';
    const name = k.names[integration.slug];

    return (
        <SettingsLayout
            title={t.settings.vereniging.title}
            crumbs={[{ href: KOPPELINGEN, label: t.settings.vereniging.sections.koppelingen }, { label: name }]}
            sections={sections}
            current={KOPPELINGEN}
        >
            <div className="flex flex-col gap-1">
                <h3 className="flex flex-wrap items-center gap-2 text-lg font-semibold">
                    {name}
                    <StatusBadge integration={integration} />
                </h3>
                <p className="text-sm text-muted-foreground">{line ?? describe(k, integration, connected)}</p>
            </div>
            {outcome && (
                <Alert
                    variant={
                        typeof flash === 'string' &&
                        ['connected', 'reading', 'queued', 'webhook', 'fetching'].includes(flash)
                            ? 'default'
                            : 'destructive'
                    }
                >
                    <AlertDescription>{outcome}</AlertDescription>
                </Alert>
            )}
            {children}
            {canEdit &&
                integration.connect !== 'switch' &&
                (connected || (integration.available && integration.eligible)) && (
                    <div className="flex flex-wrap gap-2">
                        {connected ? actions : <Connect integration={integration} />}
                    </div>
                )}
        </SettingsLayout>
    );
}
