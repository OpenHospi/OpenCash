// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import type { ReactNode } from 'react';

import { SettingsLayout } from '@/components/settings-layout';
import { useMessages } from '@/lang';

export type AccountSection = 'profiel' | 'passkeys' | 'herstelcodes' | 'weergave' | 'sessies' | 'apps';

const sections: AccountSection[] = ['profiel', 'passkeys', 'herstelcodes', 'weergave', 'sessies', 'apps'];

/** The signed-in person's own settings, in the layout of the vereniging's. */
export function AccountLayout({
    current,
    action,
    children,
}: {
    current: AccountSection;
    action?: ReactNode;
    children: ReactNode;
}) {
    const t = useMessages();
    const labels = t.settings.myAccount.sections;

    return (
        <SettingsLayout
            title={t.settings.myAccount.title}
            sections={sections.map((key) => ({ href: `/account/${key}`, label: labels[key] }))}
            current={`/account/${current}`}
            action={action}
        >
            {children}
        </SettingsLayout>
    );
}
