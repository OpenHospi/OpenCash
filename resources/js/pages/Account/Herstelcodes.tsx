// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, router, usePage } from '@inertiajs/react';

import { AccountLayout } from '@/components/account-layout';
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
import { Button } from '@/components/ui/button';
import { useMessages, validationMessage } from '@/lang';
import { failureMessage, getPasskey, type RequestOptions, usePasskeyCeremony, usePasskeysSupported } from '@/passkey';

interface Props {
    left: number;
    total: number;
    /** The challenge to sign in afresh with a passkey; null for a user without one, who has no codes. */
    confirm: RequestOptions | null;
}

/**
 * How many recovery codes the user has left. A new set asks a fresh passkey sign-in first and
 * replaces the old codes at once (ASVS 5.0 7.5.1).
 */
export default function Herstelcodes({ left, total, confirm }: Props) {
    const t = useMessages();
    const m = t.myAccount;
    const { errors } = usePage<{ errors: Record<string, string> }>().props;
    const { busy, failure, run } = usePasskeyCeremony();
    const supported = usePasskeysSupported();
    const message =
        supported === false
            ? t.passkey.unsupported
            : failure
              ? failureMessage(t, failure, m.cancelled)
              : errors.credential
                ? validationMessage(t, errors.credential)
                : null;

    const renew = (options: RequestOptions) =>
        run(
            (signal) => getPasskey(options, { signal }),
            (confirmation, done) => router.post('/account/herstelcodes', { confirmation }, { onFinish: done }),
        );

    return (
        <AccountLayout current="herstelcodes">
            {confirm === null ? (
                <p>
                    {m.noCodes}{' '}
                    <Link href="/account/passkeys" className="underline underline-offset-4">
                        {m.addPasskey}
                    </Link>
                </p>
            ) : (
                <div className="flex flex-col items-start gap-4">
                    <p>{m.codesLeft(left, total)}</p>
                    <div role="alert" aria-live="assertive" className="w-full empty:hidden">
                        {message && (
                            <Alert
                                variant={
                                    errors.credential || (failure && failure !== 'cancelled')
                                        ? 'destructive'
                                        : 'default'
                                }
                            >
                                <AlertDescription>{message}</AlertDescription>
                            </Alert>
                        )}
                    </div>
                    <AlertDialog>
                        <AlertDialogTrigger render={<Button variant="outline" disabled={busy || supported !== true} />}>
                            {m.newCodes}
                        </AlertDialogTrigger>
                        <AlertDialogContent>
                            <AlertDialogHeader>
                                <AlertDialogTitle>{m.newCodesTitle}</AlertDialogTitle>
                                <AlertDialogDescription>{m.newCodesLine}</AlertDialogDescription>
                            </AlertDialogHeader>
                            <AlertDialogFooter>
                                <AlertDialogCancel>{t.common.cancel}</AlertDialogCancel>
                                <AlertDialogAction onClick={() => void renew(confirm)}>{m.newCodes}</AlertDialogAction>
                            </AlertDialogFooter>
                        </AlertDialogContent>
                    </AlertDialog>
                </div>
            )}
        </AccountLayout>
    );
}
