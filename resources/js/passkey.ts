// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import type { FormDataConvertible, RequestPayload } from '@inertiajs/core';
import { useSyncExternalStore } from 'react';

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

const neverChanges = () => () => undefined;

/**
 * Tells whether the browser reads WebAuthn options from JSON, for rendering: `undefined` on the
 * server and while the page hydrates, so the server's HTML and the first client render agree.
 */
export function usePasskeysSupported(): boolean | undefined {
    return useSyncExternalStore(neverChanges, passkeysSupported, () => undefined);
}

/** Asks the authenticator for a new passkey and returns its answer as JSON for the server. */
export async function createPasskey(options: CreationOptions): Promise<PasskeyAnswer> {
    const publicKey = PublicKeyCredential.parseCreationOptionsFromJSON(options.publicKey);
    const credential = (await navigator.credentials.create({ publicKey })) as PublicKeyCredential;
    // JSON.stringify calls the credential's toJSON(), so the answer posts as plain JSON.
    return JSON.parse(JSON.stringify(credential));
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
export async function getPasskey(
    options: RequestOptions,
    request: { signal?: AbortSignal; conditional?: boolean } = {},
): Promise<PasskeyAnswer> {
    const publicKey = PublicKeyCredential.parseRequestOptionsFromJSON(options.publicKey);
    const credential = (await navigator.credentials.get({
        publicKey,
        signal: request.signal,
        mediation: request.conditional ? 'conditional' : undefined,
    })) as PublicKeyCredential;
    return JSON.parse(JSON.stringify(credential));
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
