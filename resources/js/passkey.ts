// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import type { FormDataConvertible, RequestPayload } from '@inertiajs/core';
import { router } from '@inertiajs/react';
import { useEffect, useRef, useState, useSyncExternalStore } from 'react';

import type { Messages } from '@/lang/nl';

/** The authenticator's answer as `PublicKeyCredential.toJSON()` gives it, ready to post. */
export type PasskeyAnswer = Record<string, FormDataConvertible>;

/** The sign-in options the server sends; webauthn-rs also asks for the `uvm` extension (WebAuthn Level 2, 10.5). */
export interface RequestOptions {
    publicKey: PublicKeyCredentialRequestOptionsJSON & { extensions?: { uvm?: boolean } };
}

/**
 * The enrolment options the server sends; webauthn-rs 0.6 also asks for `uvm` and for the CTAP 2.1
 * `credProtect` extension, whose fields it writes at the top of `extensions`.
 */
export interface CreationOptions {
    publicKey: PublicKeyCredentialCreationOptionsJSON & {
        extensions?: {
            uvm?: boolean;
            credentialProtectionPolicy?:
                | 'userVerificationOptional'
                | 'userVerificationOptionalWithCredentialIDList'
                | 'userVerificationRequired';
            enforceCredentialProtectionPolicy?: boolean;
        };
    };
}

/** Tells whether the browser reads WebAuthn options from JSON (WebAuthn Level 3, 5.1.8 and 5.1.9). */
export function passkeysSupported(): boolean {
    return (
        typeof window !== 'undefined' &&
        'PublicKeyCredential' in window &&
        typeof PublicKeyCredential.parseRequestOptionsFromJSON === 'function'
    );
}

/** Tells whether page props carry WebAuthn options, which hold a challenge of the server. */
export function holdsPasskeyChallenge(props: object): boolean {
    return Object.values(props).some((value) => typeof value === 'object' && value !== null && 'publicKey' in value);
}

const neverChanges = () => () => undefined;

/**
 * Tells whether the browser reads WebAuthn options from JSON, for rendering: `undefined` on the
 * server and while the page hydrates, so the server's HTML and the first client render agree.
 */
export function usePasskeysSupported(): boolean | undefined {
    return useSyncExternalStore(neverChanges, passkeysSupported, () => undefined);
}

/** Why a ceremony ended without an answer, each with its own message. */
export type PasskeyFailure = 'cancelled' | 'exists' | 'device' | 'insecure' | 'timedOut' | 'invalid';

/** Reads why a ceremony failed from the name of its error (WebAuthn Level 3, 5.1.3 and 5.1.4). */
export function failureOf(error: unknown): PasskeyFailure {
    // parse*FromJSON throws a TypeError on options it cannot read (5.1.8 and 5.1.9).
    if (error instanceof TypeError) {
        return 'invalid';
    }
    switch (error instanceof DOMException ? error.name : null) {
        case 'TimeoutError':
            return 'timedOut';
        // NOTE: 5.1.3: the authenticator recognized an entry in excludeCredentials.
        case 'InvalidStateError':
            return 'exists';
        case 'NotSupportedError':
        case 'ConstraintError':
            return 'device';
        case 'SecurityError':
            return 'insecure';
        default:
            // NotAllowedError covers the user's cancel and most other refusals of the browser.
            return 'cancelled';
    }
}

/** The WebAuthn request still open in this document, which the next one ends first. */
let open: { abort: AbortController; settled: Promise<unknown> } | null = null;

/** How long a new request waits for an aborted one to let go. */
const LET_GO = 1000;

/** How long after the ceremony's own timeout a request that never settled is ended. */
const WATCHDOG_MARGIN = 5000;

/**
 * Runs one WebAuthn request at a time and returns its credential as JSON for the server. A new
 * request aborts the open one and starts once that one let go, or after a second; an Inertia visit to
 * another page and `signal` abort it too. A request that outlives its timeout ends with a
 * `TimeoutError`, and one that ends without a credential rejects.
 */
// NOTE: WebAuthn Level 3, 1.3.4 and 5.6; WebKit bug 273712: Safari may leave a request unsettled
// with no sheet. Without an open request the call starts in the click's task, keeping the user
// activation Safari asks for (https://webkit.org/blog/11312/meet-face-id-and-touch-id-for-the-web/).
function ceremony(
    request: (signal: AbortSignal) => Promise<Credential | null>,
    { signal, timeout }: { signal?: AbortSignal; timeout?: number },
): Promise<PasskeyAnswer> {
    const previous = open;
    const abort = new AbortController();
    const ends = signal ? AbortSignal.any([signal, abort.signal]) : abort.signal;
    // A partial reload keeps the page, so only a visit to a page ends the request.
    const stopOnVisit = router.on('start', ({ detail }) => {
        if (detail.visit.only.length === 0) {
            abort.abort();
        }
    });
    let expire: (reason: unknown) => void = () => undefined;
    const expired = new Promise<never>((_, reject) => {
        expire = reject;
    });
    const watchdog =
        timeout === undefined
            ? undefined
            : setTimeout(() => {
                  const reason = new DOMException('The passkey did not answer.', 'TimeoutError');
                  abort.abort(reason);
                  // A browser that ignores the abort still ends the call here.
                  expire(reason);
              }, timeout + WATCHDOG_MARGIN);
    let asked: Promise<Credential | null>;
    if (previous) {
        previous.abort.abort();
        const letGo = new Promise((resolve) => setTimeout(resolve, LET_GO));
        asked = Promise.race([previous.settled, letGo]).then(() => request(ends));
    } else {
        asked = request(ends);
    }
    // The next request waits for the browser's own call to settle, which says it let go.
    const settled = asked.catch(() => undefined);
    open = { abort, settled };
    void settled.then(() => {
        stopOnVisit();
        if (open?.abort === abort) {
            open = null;
        }
    });
    const answered = Promise.race([asked, expired]);
    void answered.catch(() => undefined).then(() => clearTimeout(watchdog));

    return answered.then((credential) => {
        if (credential === null) {
            throw new DOMException('The authenticator returned no credential.', 'NotAllowedError');
        }
        // JSON.stringify calls the credential's toJSON(), so the answer posts as plain JSON.
        return JSON.parse(JSON.stringify(credential)) as PasskeyAnswer;
    });
}

/** Asks the authenticator for a new passkey and returns its answer as JSON for the server. */
export function createPasskey(options: CreationOptions, signal?: AbortSignal): Promise<PasskeyAnswer> {
    const publicKey = PublicKeyCredential.parseCreationOptionsFromJSON(options.publicKey);

    return ceremony((signal) => navigator.credentials.create({ publicKey, signal }), {
        signal,
        timeout: options.publicKey.timeout,
    });
}

/** The message of a failed ceremony; `cancelled` is the page's own words for a cancel. */
export function failureMessage(t: Messages, failure: PasskeyFailure, cancelled: string): string {
    return failure === 'cancelled' ? cancelled : t.passkey.failures[failure];
}

/**
 * Runs a page's passkey ceremonies from its buttons: `run` asks the authenticator, then hands the
 * answer to `send` with a `done` to call when the request ends. `failure` says why the last one
 * failed; `busy` holds while an answer is sent. Leaving the page aborts the ceremony.
 */
// NOTE: the button stays enabled while the browser asks, so a second click starts afresh when Safari
// shows no sheet (WebKit bug 273712); the browser's own sheet keeps the page from a click meanwhile.
export function usePasskeyCeremony() {
    const [busy, setBusy] = useState(false);
    const [failure, setFailure] = useState<PasskeyFailure | null>(null);
    const leaving = useRef(new AbortController());
    useEffect(() => {
        const abort = new AbortController();
        leaving.current = abort;
        return () => abort.abort();
    }, []);

    async function run<T>(ask: (signal: AbortSignal) => Promise<T>, send: (answer: T, done: () => void) => void) {
        const signal = leaving.current.signal;
        setFailure(null);
        try {
            const answer = await ask(signal);
            setBusy(true);
            send(answer, () => setBusy(false));
        } catch (error) {
            if (!signal.aborted) {
                setFailure(failureOf(error));
            }
        }
    }

    return { busy, failure, run };
}

/** Tells whether the browser offers passkeys in the autofill of a `webauthn` field (WebAuthn Level 3, 5.1). */
export async function conditionalMediationAvailable(): Promise<boolean> {
    if (!passkeysSupported()) {
        return false;
    }
    // NOTE: some headless and embedded browsers reject this check; no autofill then.
    return (await PublicKeyCredential.isConditionalMediationAvailable?.().catch(() => false)) === true;
}

/**
 * Asks the authenticator to sign the challenge with a passkey and returns its answer as JSON.
 *
 * `conditional` waits for the user to pick a passkey in the autofill instead of opening a prompt.
 */
export function getPasskey(
    options: RequestOptions,
    request: { signal?: AbortSignal; conditional?: boolean } = {},
): Promise<PasskeyAnswer> {
    if (request.conditional && open) {
        // The autofill waits in the background, so it never ends a prompt the user opened.
        return Promise.reject(new DOMException('Another passkey request is open.', 'AbortError'));
    }
    const publicKey = PublicKeyCredential.parseRequestOptionsFromJSON(options.publicKey);
    const mediation = request.conditional ? 'conditional' : undefined;

    // The autofill waits for the user's pick as long as the page is open, so it has no watchdog.
    return ceremony(
        (signal) =>
            navigator.credentials.get({ publicKey, signal, mediation }).catch((error: unknown) => {
                // WebAuthn Level 3 lists no InvalidStateError for get(); browsers use it for a request
                // still in progress, so it reads as a refusal, never as an existing passkey.
                throw error instanceof DOMException && error.name === 'InvalidStateError'
                    ? new DOMException(error.message, 'NotAllowedError')
                    : error;
            }),
        { signal: request.signal, timeout: request.conditional ? undefined : options.publicKey.timeout },
    );
}

/**
 * Tells the authenticator that the server no longer knows the passkey of `answer`, after the
 * server refused it as `passkeyUnknown`, so the browser stops offering it (WebAuthn Level 3,
 * 5.1.10.2). Browsers without the signal methods skip it.
 */
export function forgetUnknownPasskey(
    errors: Record<string, string>,
    options: RequestOptions,
    answer: RequestPayload,
): void {
    const id = answer instanceof FormData ? null : answer.id;
    if (
        errors.credential !== 'passkeyUnknown' ||
        typeof id !== 'string' ||
        !passkeysSupported() ||
        !('signalUnknownCredential' in PublicKeyCredential)
    ) {
        return;
    }
    // An absent rpId means the effective domain (WebAuthn Level 3, 5.1.4.1).
    const rpId = options.publicKey.rpId ?? window.location.hostname;
    // NOTE: WebAuthn Level 3, 5.1.10: a signal never says whether it worked, and a rejection
    // only means the options were malformed; the sign-in page stays as it is either way.
    PublicKeyCredential.signalUnknownCredential({ rpId, credentialId: id }).catch(() => undefined);
}
