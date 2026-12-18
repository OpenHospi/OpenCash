// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { usePage } from '@inertiajs/react';
import { CloudIcon, InfoIcon, KeyRoundIcon, MonitorIcon, MoonIcon, PlusIcon, SunIcon, Trash2Icon } from 'lucide-react';

import { RowActions } from '@/components/row-actions';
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
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Field, FieldDescription, FieldGroup, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Item, ItemActions, ItemContent, ItemDescription, ItemGroup, ItemMedia, ItemTitle } from '@/components/ui/item';
import { RadioGroup, RadioGroupItem } from '@/components/ui/radio-group';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip';
import { chooseLanguage } from '@/components/LanguageSwitch';
import { isTheme, themes, useTheme } from '@/components/theme-provider';
import { locales, useFormat, useMessages } from '@/lang';
import type { Messages } from '@/lang/nl';

type Section = keyof Messages['settings']['myAccount']['sections'];
interface Passkey {
    id: number;
    name: string;
    created: string;
    used: string | null;
    backedUp: boolean;
    deviceBound: boolean;
}

type Props =
    | { section: 'profiel'; data: { name: string; email: string } }
    | { section: 'passkeys'; data: { passkeys: Passkey[] } }
    | { section: 'herstelcodes'; data: { left: number; total: number } }
    | { section: 'weergave' | 'sessies'; data: Record<string, never> };

/** The signed-in person's own settings in the same layout as the vereniging's. */
export default function Account(props: Props) {
    const t = useMessages();
    const sections = t.settings.myAccount.sections;
    const href = (key: Section) => `/_fixtures/account/${key}`;

    return (
        <SettingsLayout
            title={t.settings.myAccount.title}
            sections={(Object.keys(sections) as Section[]).map((key) => ({ href: href(key), label: sections[key] }))}
            current={href(props.section)}
            action={props.section === 'passkeys' && <AddPasskey />}
        >
            <Body {...props} />
        </SettingsLayout>
    );
}

function AddPasskey() {
    const t = useMessages();
    return (
        <Button>
            <PlusIcon data-icon="inline-start" />
            {t.myAccount.addPasskey}
        </Button>
    );
}

function Body(props: Props) {
    const t = useMessages();
    const m = t.myAccount;
    const { date } = useFormat();

    switch (props.section) {
        case 'profiel':
            return (
                <FieldGroup>
                    <Field>
                        <FieldLabel htmlFor="profile-name">{t.common.name}</FieldLabel>
                        <Input
                            id="profile-name"
                            defaultValue={props.data.name}
                            readOnly
                            aria-describedby="profile-why"
                        />
                    </Field>
                    <Field>
                        <FieldLabel htmlFor="profile-email">{t.common.email}</FieldLabel>
                        <Input
                            id="profile-email"
                            type="email"
                            defaultValue={props.data.email}
                            readOnly
                            aria-describedby="profile-why"
                        />
                    </Field>
                    <FieldDescription id="profile-why">{m.readOnlyWhy}</FieldDescription>
                </FieldGroup>
            );
        case 'passkeys':
            return (
                <ItemGroup className="gap-2" aria-label={m.passkeysCaption}>
                    {props.data.passkeys.map((passkey) => (
                        <Item key={passkey.id} variant="outline">
                            <ItemMedia variant="icon">
                                {passkey.deviceBound ? <KeyRoundIcon /> : <CloudIcon />}
                            </ItemMedia>
                            <ItemContent className="min-w-0">
                                <ItemTitle className="line-clamp-none max-w-full flex-wrap">
                                    <span className="min-w-0 wrap-anywhere">{passkey.name}</span>
                                    <Tooltip>
                                        <TooltipTrigger
                                            render={<Badge variant="outline" className="font-normal" tabIndex={0} />}
                                        >
                                            <InfoIcon />
                                            {passkey.deviceBound
                                                ? m.notBackedUp
                                                : passkey.backedUp
                                                  ? m.backedUp
                                                  : m.canBackUp}
                                        </TooltipTrigger>
                                        <TooltipContent>{m.backupWhy}</TooltipContent>
                                    </Tooltip>
                                </ItemTitle>
                                <ItemDescription>
                                    {m.created(date(passkey.created))} ·{' '}
                                    {passkey.used ? m.used(date(passkey.used)) : m.unused}
                                </ItemDescription>
                            </ItemContent>
                            <ItemActions>
                                <RowActions
                                    name={passkey.name}
                                    actions={[
                                        {
                                            label: t.common.remove,
                                            icon: Trash2Icon,
                                            destructive: true,
                                            onSelect: () => undefined,
                                        },
                                    ]}
                                />
                            </ItemActions>
                        </Item>
                    ))}
                </ItemGroup>
            );
        case 'herstelcodes':
            return (
                <div className="flex flex-col items-start gap-4">
                    <p>{m.codesLeft(props.data.left, props.data.total)}</p>
                    <AlertDialog>
                        <AlertDialogTrigger render={<Button variant="outline" />}>{m.newCodes}</AlertDialogTrigger>
                        <AlertDialogContent>
                            <AlertDialogHeader>
                                <AlertDialogTitle>{m.newCodesTitle}</AlertDialogTitle>
                                <AlertDialogDescription>{m.newCodesLine}</AlertDialogDescription>
                            </AlertDialogHeader>
                            <AlertDialogFooter>
                                <AlertDialogCancel>{t.common.cancel}</AlertDialogCancel>
                                <AlertDialogAction>{m.newCodes}</AlertDialogAction>
                            </AlertDialogFooter>
                        </AlertDialogContent>
                    </AlertDialog>
                </div>
            );
        case 'weergave':
            return <Weergave />;
        case 'sessies':
            return (
                <div className="flex flex-col items-start gap-4">
                    <p className="text-muted-foreground">{m.endAllLine}</p>
                    <Button variant="destructive">{t.session.endAll}</Button>
                </div>
            );
    }
}

const themeIcons = { system: MonitorIcon, light: SunIcon, dark: MoonIcon };

/** The language and the theme on one page. */
function Weergave() {
    const m = useMessages().myAccount;
    const { locale } = usePage().props;
    const { theme, setTheme } = useTheme();

    return (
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
    );
}
