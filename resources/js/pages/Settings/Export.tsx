// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { DownloadIcon } from 'lucide-react';

import { BoekjaarSelect, type Boekjaren } from '@/components/boekjaar-select';
import { SettingsLayout } from '@/components/settings-layout';
import { buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from '@/components/ui/card';
import { useMessages } from '@/lang';
import { useVerenigingSections } from '@/lib/settings-sections';

type Props = {
    boekjaren: Boekjaren;
    canExport: boolean;
};

const exportSection = '/settings/export';

// The settings section Export en opzeggen: the full export of one boekjaar as a ZIP, which the
// penningmeester and the bestuur download.
export default function Export({ boekjaren, canExport }: Props) {
    const t = useMessages();
    const sections = useVerenigingSections();

    return (
        <SettingsLayout title={t.settings.vereniging.title} sections={sections} current={exportSection}>
            <Card>
                <CardHeader>
                    <CardTitle>{t.exportAndLeave.export}</CardTitle>
                    <CardDescription>{t.exportAndLeave.exportLine}</CardDescription>
                </CardHeader>
                <CardContent>
                    <BoekjaarSelect boekjaren={boekjaren} href={exportSection} />
                </CardContent>
                {canExport && (
                    <CardFooter>
                        <a href={`/exports/${boekjaren.shown}`} download className={buttonVariants()}>
                            <DownloadIcon data-icon="inline-start" />
                            {t.exportExtra.download}
                        </a>
                    </CardFooter>
                )}
            </Card>
        </SettingsLayout>
    );
}
