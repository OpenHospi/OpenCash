// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { usePage } from '@inertiajs/react';
import { MonitorIcon, MoonIcon, SunIcon } from 'lucide-react';

import { AccountLayout } from '@/components/account-layout';
import { chooseLanguage } from '@/components/LanguageSwitch';
import { isTheme, themes, useTheme } from '@/components/theme-provider';
import { Field, FieldGroup, FieldLabel } from '@/components/ui/field';
import { RadioGroup, RadioGroupItem } from '@/components/ui/radio-group';
import { locales, useMessages } from '@/lang';

const themeIcons = { system: MonitorIcon, light: SunIcon, dark: MoonIcon };

/** The language, kept on the account, and the theme, kept in this browser. */
export default function Weergave() {
    const m = useMessages().myAccount;
    const { locale } = usePage().props;
    const { theme, setTheme } = useTheme();

    return (
        <AccountLayout current="weergave">
            <FieldGroup>
                <Field>
                    <FieldLabel id="language-label">{m.language}</FieldLabel>
                    <RadioGroup
                        aria-labelledby="language-label"
                        value={locale}
                        onValueChange={(value: string) => chooseLanguage(value)}
                    >
                        {locales.map(({ code, name }) => (
                            <Field key={code} orientation="horizontal">
                                <RadioGroupItem id={`language-${code}`} value={code} />
                                <FieldLabel htmlFor={`language-${code}`} lang={code} className="font-normal">
                                    {name}
                                </FieldLabel>
                            </Field>
                        ))}
                    </RadioGroup>
                </Field>
                <Field>
                    <FieldLabel id="theme-label">{m.theme}</FieldLabel>
                    <RadioGroup
                        aria-labelledby="theme-label"
                        value={theme}
                        onValueChange={(value) => isTheme(value) && setTheme(value)}
                    >
                        {themes.map((option) => {
                            const Icon = themeIcons[option];
                            return (
                                <Field key={option} orientation="horizontal">
                                    <RadioGroupItem id={`theme-${option}`} value={option} />
                                    <FieldLabel htmlFor={`theme-${option}`} className="font-normal">
                                        <Icon aria-hidden />
                                        {m.themes[option]}
                                    </FieldLabel>
                                </Field>
                            );
                        })}
                    </RadioGroup>
                </Field>
            </FieldGroup>
        </AccountLayout>
    );
}
