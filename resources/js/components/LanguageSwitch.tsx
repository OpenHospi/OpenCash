// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router, usePage } from '@inertiajs/react';
import { ChevronDownIcon, GlobeIcon } from 'lucide-react';

import { Button } from '@/components/ui/button';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuRadioGroup,
    DropdownMenuRadioItem,
    DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { isLocale, locales, useMessages, validationMessage } from '@/lang';

/**
 * Stores the chosen language in the session. The new page's server head is applied with a client
 * visit, because Inertia takes a new head only on a visit to another URL (#392).
 */
export function chooseLanguage(locale: string) {
    if (!isLocale(locale)) {
        return;
    }
    router.put(
        '/language',
        { locale },
        {
            preserveScroll: true,
            onSuccess: () => router.replace({ preserveScroll: true, preserveState: true }),
        },
    );
}

/** Lists every language of the interface by its own name, with a check on the current one. */
export function LanguageRadioGroup() {
    const { locale } = usePage().props;

    return (
        <DropdownMenuRadioGroup value={locale} onValueChange={(value: string) => chooseLanguage(value)}>
            {locales.map(({ code, name }) => (
                <DropdownMenuRadioItem key={code} value={code} lang={code} closeOnClick>
                    {name}
                </DropdownMenuRadioItem>
            ))}
        </DropdownMenuRadioGroup>
    );
}

/**
 * Offers the languages of the interface behind a button with the current one's own name. Its hover
 * tints whatever lies beneath, because the sign-in and signup frames are the muted colour itself. A
 * page with two switches shows a refusal at the first only, so it is announced once.
 */
export function LanguageSwitch({ quiet = false }: { quiet?: boolean }) {
    const t = useMessages();
    const error = usePage().props.errors.locale;

    return (
        <div className="flex flex-col items-end gap-1">
            <DropdownMenu>
                <DropdownMenuTrigger
                    render={
                        <Button
                            variant="ghost"
                            className="hover:bg-foreground/8 aria-expanded:bg-foreground/8 dark:hover:bg-foreground/12"
                            aria-label={`${t.language.choose}, ${t.language.name}`}
                        />
                    }
                >
                    <GlobeIcon aria-hidden="true" />
                    {t.language.name}
                    <ChevronDownIcon data-icon="inline-end" className="text-muted-foreground" aria-hidden="true" />
                </DropdownMenuTrigger>
                <DropdownMenuContent align="end" className="w-auto">
                    <LanguageRadioGroup />
                </DropdownMenuContent>
            </DropdownMenu>
            {error && !quiet && <p role="alert">{validationMessage(t, error)}</p>}
        </div>
    );
}
