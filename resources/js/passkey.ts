// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import type { FormDataConvertible } from '@inertiajs/core';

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

/** Asks the authenticator for a new passkey and returns its answer as JSON for the server. */
export async function createPasskey(options: CreationOptions): Promise<PasskeyAnswer> {
    const publicKey = PublicKeyCredential.parseCreationOptionsFromJSON(options.publicKey);
    const credential = (await navigator.credentials.create({ publicKey })) as PublicKeyCredential;
    // JSON.stringify calls the credential's toJSON(), so the answer posts as plain JSON.
    return JSON.parse(JSON.stringify(credential));
}

/** Tells whether the browser offers passkeys in the autofill of a `webauthn` field (WebAuthn Level 3, 5.1). */
export async function conditionalMediationAvailable(): Promise<boolean> {
    return passkeysSupported() && (await PublicKeyCredential.isConditionalMediationAvailable?.()) === true;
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
