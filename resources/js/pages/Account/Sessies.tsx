// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router, usePage } from '@inertiajs/react';
import { MonitorSmartphoneIcon } from 'lucide-react';
import { useState } from 'react';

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
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Item, ItemContent, ItemDescription, ItemGroup, ItemMedia, ItemTitle } from '@/components/ui/item';
import { useFormat, useMessages, validationMessage } from '@/lang';
import {
    failureMessage,
    getPasskey,
    type PasskeyAnswer,
    type RequestOptions,
    usePasskeyCeremony,
    usePasskeysSupported,
} from '@/passkey';

interface Session {
    /** The platform and the browser the session's last request reported; null when it named none. */
    platform: string | null;
    browser: string | null;
    lastActive: string;
    current: boolean;
}

interface Props {
    sessions: Session[];
    /** The challenge to sign in afresh with a passkey before ending the others; null without a passkey. */
    confirm: RequestOptions | null;
    /** Whether the user, without a passkey, signs in again at the vereniging's issuer instead. */
    issuer: boolean;
    /** Whether that sign-in again is fresh enough to end the others now. */
    reauthenticated: boolean;
}

/**
 * Where the user is signed in, this browser first marked. Ending every other session asks a fresh
 * sign-in first (ASVS 5.0 7.5.2).
 */
export default function Sessies({ sessions, confirm, issuer, reauthenticated }: Props) {
    const t = useMessages();
    const m = t.myAccount;
    const { dateTime } = useFormat();
    const page = usePage<{ errors: Record<string, string> }>();
    const { errors } = page.props;
    const ended = page.flash.endedOthers === true;
    const { busy, failure, run } = usePasskeyCeremony();
    const [ending, setEnding] = useState(false);
    const others = sessions.some((session) => !session.current);
    const supported = usePasskeysSupported();
    const alert = failure
        ? failureMessage(t, failure, m.cancelled)
        : errors.credential
          ? validationMessage(t, errors.credential)
          : null;

    function end(confirmation: PasskeyAnswer | undefined, done: () => void) {
        router.delete('/sessions/others', {
            data: confirmation === undefined ? {} : { confirmation },
            preserveScroll: true,
            onFinish: done,
        });
    }

    function endOthers() {
        if (confirm === null) {
            setEnding(true);
            end(undefined, () => setEnding(false));
            return;
        }
        void run((signal) => getPasskey(confirm, { signal }), end);
    }

    return (
        <AccountLayout current="sessies">
            <ItemGroup className="gap-2" aria-label={m.sessionsCaption}>
                {sessions.map((session, index) => (
                    <Item key={index} variant="outline">
                        <ItemMedia variant="icon">
                            <MonitorSmartphoneIcon />
                        </ItemMedia>
                        <ItemContent className="min-w-0">
                            <ItemTitle className="flex-wrap">
                                {[session.platform, session.browser].filter(Boolean).join(' · ') || m.unknownDevice}
                                {session.current && <Badge variant="secondary">{m.thisDevice}</Badge>}
                            </ItemTitle>
                            <ItemDescription>{m.lastActive(dateTime(session.lastActive))}</ItemDescription>
                        </ItemContent>
                    </Item>
                ))}
            </ItemGroup>
            <p role="status" className="empty:hidden">
                {ended ? m.endedOthers : !others ? m.onlyHere : ''}
            </p>
            <div role="alert" aria-live="assertive" className="empty:hidden">
                {alert && (
                    <Alert variant={errors.credential ? 'destructive' : 'default'}>
                        <AlertDescription>{alert}</AlertDescription>
                    </Alert>
                )}
            </div>
            {others && issuer && !reauthenticated && (
                <form
                    className="flex flex-col gap-4"
                    onSubmit={(event) => {
                        event.preventDefault();
                        router.post('/account/passkeys/issuer', { back: 'sessies' });
                    }}
                >
                    <p>{m.issuerFirst}</p>
                    <Button type="submit" variant="outline" className="self-start">
                        {m.next}
                    </Button>
                </form>
            )}
            {others && (confirm !== null || reauthenticated) && (
                <AlertDialog>
                    <AlertDialogTrigger
                        render={
                            <Button
                                variant="destructive"
                                className="self-start"
                                disabled={busy || ending || (confirm !== null && supported !== true)}
                            />
                        }
                    >
                        {m.endOthers}
                    </AlertDialogTrigger>
                    <AlertDialogContent>
                        <AlertDialogHeader>
                            <AlertDialogTitle>{m.endOthersTitle}</AlertDialogTitle>
                            <AlertDialogDescription>{m.endOthersConfirm}</AlertDialogDescription>
                        </AlertDialogHeader>
                        <AlertDialogFooter>
                            <AlertDialogCancel>{t.common.cancel}</AlertDialogCancel>
                            <AlertDialogAction variant="destructive" onClick={() => endOthers()}>
                                {m.endOthers}
                            </AlertDialogAction>
                        </AlertDialogFooter>
                    </AlertDialogContent>
                </AlertDialog>
            )}
        </AccountLayout>
    );
}
