// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { usePage } from '@inertiajs/react';
import { InfoIcon } from 'lucide-react';

import { AuthFrame } from '@/components/auth-frame';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { useMessages } from '@/lang';

/** The admin dashboard's one way in: OpenHospi's own Google Workspace. */
export default function SignIn({ base, enabled }: { base: string; enabled: boolean }) {
    const a = useMessages().admin;
    const outcome = usePage().flash.signIn;
    const message = !enabled
        ? a.signInOff
        : outcome === 'refused'
          ? a.signInRefused
          : outcome === 'unavailable'
            ? a.signInUnavailable
            : outcome === 'groups'
              ? a.signInGroups
              : null;

    return (
        <AuthFrame title={a.signInTitle}>
            <Card>
                <CardHeader>
                    <CardTitle>
                        <h1>{a.signInTitle}</h1>
                    </CardTitle>
                </CardHeader>
                <CardContent className="flex flex-col gap-4">
                    {message && (
                        <Alert role={enabled ? 'alert' : undefined}>
                            <InfoIcon />
                            <AlertDescription>{message}</AlertDescription>
                        </Alert>
                    )}
                    {enabled && (
                        <Button nativeButton={false} render={<a href={`${base}/auth/google/redirect`} />}>
                            {a.google}
                        </Button>
                    )}
                </CardContent>
            </Card>
        </AuthFrame>
    );
}
