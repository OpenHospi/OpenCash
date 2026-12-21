// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router, usePage } from '@inertiajs/react';
import { CircleAlertIcon, TriangleAlertIcon } from 'lucide-react';
import { useState } from 'react';

import { AuthFrame } from '@/components/auth-frame';
import { Hint } from '@/components/hint';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardFooter, CardHeader } from '@/components/ui/card';
import { Spinner } from '@/components/ui/spinner';
import { useMessages, validationMessage } from '@/lang';
import type { Messages } from '@/lang/nl';
import {
    failureMessage,
    getPasskey,
    type PasskeyAnswer,
    type RequestOptions,
    usePasskeyCeremony,
    usePasskeysSupported,
} from '@/passkey';

type Scope = keyof Messages['oauthConsent']['scopes'];
type Problem = keyof Messages['oauthConsent']['problems'];

type Props =
    | { problem: Problem; vereniging: string }
    | {
          problem: null;
          vereniging: string;
          client: { name: string; host: string };
          redirectHost: string;
          localOnly: boolean;
          scopes: Scope[];
          /** The challenge to sign in afresh with a passkey before allowing; null within 10 minutes of signing in. */
          confirm: RequestOptions | null;
          /** Whether the user, without a passkey, signs in again at the vereniging's issuer first. */
          signInAgain: boolean;
      };

/**
 * Asks the signed-in user whether an MCP client may act for them in the vereniging: who the client
 * is, where it sends the answer, what it may do and how long. Without a valid request or with the
 * MCP-koppeling off, it says why and offers nothing.
 */
export default function OAuthConsent(props: Props) {
    const o = useMessages().oauthConsent;

    return (
        <AuthFrame title={o.title}>
            <Card>{props.problem === null ? <Consent {...props} /> : <Refused {...props} />}</Card>
        </AuthFrame>
    );
}

/** The reason the page offers nothing. */
function Refused({ problem, vereniging }: { problem: Problem; vereniging: string }) {
    const o = useMessages().oauthConsent;
    const message = o.problems[problem];

    return (
        <>
            <CardHeader>
                <h1 className="text-xl font-semibold">{o.notConnected}</h1>
            </CardHeader>
            <CardContent className="flex gap-3">
                <CircleAlertIcon aria-hidden className="mt-0.5 size-5 shrink-0 text-muted-foreground" />
                <p>{typeof message === 'function' ? message(vereniging) : message}</p>
            </CardContent>
        </>
    );
}

/**
 * The client's host first, since its name is only what it calls itself, then where it sends the
 * answer, the scopes in words and the lifetime, with Toestaan and Weigeren. A session signed in
 * more than 10 minutes ago signs in afresh first (ASVS 5.0 7.5.3).
 */
function Consent({
    vereniging,
    client,
    redirectHost,
    localOnly,
    scopes,
    confirm,
    signInAgain,
}: Extract<Props, { problem: null }>) {
    const t = useMessages();
    const o = t.oauthConsent;
    const page = usePage<{ errors: Record<string, string> }>();
    const { errors } = page.props;
    const [processing, setProcessing] = useState(false);
    const { busy, failure, run } = usePasskeyCeremony();
    const supported = usePasskeysSupported();
    const alert = failure
        ? failureMessage(t, failure, o.cancelled)
        : errors.credential
          ? validationMessage(t, errors.credential)
          : null;

    const answer = (approve: boolean, confirmation?: PasskeyAnswer, done?: () => void) =>
        router.post(page.url, confirmation === undefined ? { approve } : { approve, confirmation }, {
            onStart: () => setProcessing(true),
            onFinish: () => {
                setProcessing(false);
                done?.();
            },
        });

    function approve() {
        if (confirm === null) {
            answer(true);
            return;
        }
        void run(
            (signal) => getPasskey(confirm, { signal }),
            (confirmation, done) => answer(true, confirmation, done),
        );
    }

    return (
        <>
            <CardHeader>
                <h1 className="flex flex-col gap-1">
                    <span className="text-2xl font-semibold break-all">{client.host}</span>
                    <span className="text-base font-normal break-words text-muted-foreground">
                        {o.asks(client.name, vereniging)}
                    </span>
                </h1>
            </CardHeader>
            <CardContent className="flex flex-col gap-4 text-sm">
                <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1">
                    <dt className="text-muted-foreground">{o.returnsTo}</dt>
                    <dd className="font-medium break-all">{redirectHost}</dd>
                </dl>
                {localOnly && (
                    <Alert>
                        <TriangleAlertIcon aria-hidden />
                        <AlertDescription>{o.localOnly}</AlertDescription>
                    </Alert>
                )}
                <section aria-labelledby="oauth-scopes" className="flex flex-col gap-2">
                    <div className="flex items-center gap-1">
                        <h2 id="oauth-scopes" className="font-medium">
                            {o.may}
                        </h2>
                        <Hint text={o.hint} href={t.koppelingen.mcp.manualUrl} />
                    </div>
                    <ul className="list-disc space-y-1 pl-5">
                        {scopes.map((scope) => (
                            <li key={scope}>{o.scopes[scope]}</li>
                        ))}
                    </ul>
                </section>
                <p className="text-muted-foreground">{o.lifetime}</p>
                <div role="alert" aria-live="assertive" className="empty:hidden">
                    {alert && (
                        <Alert variant={errors.credential ? 'destructive' : 'default'}>
                            <AlertDescription>{alert}</AlertDescription>
                        </Alert>
                    )}
                </div>
            </CardContent>
            <CardFooter className="flex-wrap justify-end gap-2">
                <Button variant="outline" disabled={processing} onClick={() => answer(false)}>
                    {o.deny}
                </Button>
                {signInAgain ? (
                    <Button
                        disabled={processing}
                        onClick={() => router.post('/account/passkeys/issuer', { back: 'toestemming' })}
                    >
                        {o.signInAgain}
                    </Button>
                ) : (
                    <Button disabled={processing || busy || (confirm !== null && supported !== true)} onClick={approve}>
                        {processing && <Spinner data-icon="inline-start" />}
                        {confirm === null ? o.approve : o.approveWithPasskey}
                    </Button>
                )}
            </CardFooter>
        </>
    );
}
