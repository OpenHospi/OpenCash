// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router, usePage } from '@inertiajs/react';
import { CheckIcon } from 'lucide-react';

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
import { Card, CardDescription, CardFooter, CardHeader, CardTitle } from '@/components/ui/card';
import { useVerenigingSections } from '@/lib/settings-sections';
import { useFormat, useMessages } from '@/lang';

interface Props {
    mollie: { organization: string; connectedAt: string } | null;
    mollieAvailable: boolean;
    canEdit: boolean;
}

const SETTINGS = '/settings/koppelingen';
const MOLLIE = '/integrations/mollie';

// The settings section Koppelingen: the vereniging's own Mollie account, connected through Mollie
// Connect (docs/ARCHITECTURE.md 5.1). The tokens never reach the page. Only the penningmeester of an
// approved vereniging connects or disconnects.
export default function Koppelingen({ mollie, mollieAvailable, canEdit }: Props) {
    const t = useMessages();
    const k = t.koppelingen;
    const format = useFormat();
    const sections = useVerenigingSections();
    const outcome = usePage().flash.mollie;
    const message = typeof outcome === 'string' ? k.outcomes[outcome] : undefined;

    return (
        <SettingsLayout title={t.settings.vereniging.title} sections={sections} current={SETTINGS}>
            {message && (
                <Alert variant={outcome === 'connected' ? 'default' : 'destructive'}>
                    <AlertDescription>{message}</AlertDescription>
                </Alert>
            )}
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
        </SettingsLayout>
    );
}
