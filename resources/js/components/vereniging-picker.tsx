// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router, usePage } from '@inertiajs/react';
import { BuildingIcon } from 'lucide-react';
import { useState } from 'react';

import { Alert, AlertDescription } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import {
    Command,
    CommandDialog,
    CommandEmpty,
    CommandGroup,
    CommandInput,
    CommandItem,
    CommandList,
} from '@/components/ui/command';
import { VerenigingAvatar } from '@/components/vereniging-avatar';
import { useMessages, validationMessage } from '@/lang';

/** A vereniging that signs in through its own issuer, by its KvK name and plaats. */
export interface ListedVereniging {
    id: number;
    name: string;
    city: string | null;
    /** The address of the logo the OpenCash team approved. */
    logo: string | null;
}

/** Lower-cases a text and drops its accents, so "Zwolle" finds "zwólle" and the other way round. */
function folded(text: string): string {
    return text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();
}

/** Sends the browser to the issuer of the vereniging, which remembers the pick in a cookie. */
export function signInVia(vereniging: number) {
    router.post('/sign-in/verenigingen', { vereniging });
}

function Row({ vereniging }: { vereniging: ListedVereniging }) {
    return (
        <CommandItem
            value={String(vereniging.id)}
            keywords={[vereniging.name, vereniging.city ?? '']}
            onSelect={() => signInVia(vereniging.id)}
        >
            <VerenigingAvatar name={vereniging.name} logo={vereniging.logo} />
            <span className="flex min-w-0 flex-col">
                <span className="truncate font-medium">{vereniging.name}</span>
                {vereniging.city && <span className="truncate text-xs text-muted-foreground">{vereniging.city}</span>}
            </span>
        </CommandItem>
    );
}

/**
 * Shows "Inloggen via je vereniging", which opens a search over the approved verenigingen that sign
 * in through their own issuer; the one this browser used last stands on top.
 */
export function VerenigingPicker({ last }: { last: ListedVereniging | null }) {
    const t = useMessages();
    const [open, setOpen] = useState(false);
    const [verenigingen, setVerenigingen] = useState<ListedVereniging[] | null>(null);
    const [failed, setFailed] = useState(false);
    const refused = usePage<{ errors: Record<string, string> }>().props.errors.vereniging;

    async function load() {
        setFailed(false);
        try {
            const response = await fetch('/sign-in/verenigingen', { headers: { Accept: 'application/json' } });
            if (!response.ok) {
                throw new Error(String(response.status));
            }
            setVerenigingen((await response.json()) as ListedVereniging[]);
        } catch {
            setFailed(true);
        }
    }

    function show(next: boolean) {
        setOpen(next);
        if (next && verenigingen === null) {
            void load();
        }
    }

    const others = verenigingen?.filter((vereniging) => vereniging.id !== last?.id) ?? [];

    return (
        <>
            <Button type="button" variant="outline" onClick={() => show(true)}>
                <BuildingIcon aria-hidden="true" />
                {t.signIn.viaVereniging}
            </Button>
            {refused && (
                <Alert variant="destructive">
                    <AlertDescription>{validationMessage(t, refused)}</AlertDescription>
                </Alert>
            )}
            <CommandDialog
                open={open}
                onOpenChange={show}
                title={t.signIn.chooseTitle}
                description={t.signIn.chooseDescription}
            >
                <Command
                    filter={(_, search, keywords) =>
                        (keywords ?? []).some((keyword) => folded(keyword).includes(folded(search))) ? 1 : 0
                    }
                >
                    <CommandInput placeholder={t.signIn.search} />
                    <CommandList>
                        {failed ? (
                            <Alert variant="destructive" className="m-2 w-auto">
                                <AlertDescription>{t.signIn.listFailed}</AlertDescription>
                            </Alert>
                        ) : (
                            <CommandEmpty>{verenigingen === null ? t.signIn.loading : t.signIn.none}</CommandEmpty>
                        )}
                        {last && (
                            <CommandGroup heading={t.signIn.lastUsed}>
                                <Row vereniging={last} />
                            </CommandGroup>
                        )}
                        {others.length > 0 && (
                            <CommandGroup heading={t.signIn.allVerenigingen}>
                                {others.map((vereniging) => (
                                    <Row key={vereniging.id} vereniging={vereniging} />
                                ))}
                            </CommandGroup>
                        )}
                    </CommandList>
                </Command>
            </CommandDialog>
        </>
    );
}
