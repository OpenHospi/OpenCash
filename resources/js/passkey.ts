// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import type { RequestPayload } from '@inertiajs/core';

/** Tells whether the browser reads WebAuthn options from JSON (WebAuthn Level 3, 5.1.9 and 5.1.10). */
export function passkeysSupported(): boolean {
    return (
        typeof window !== 'undefined' &&
        'PublicKeyCredential' in window &&
        typeof PublicKeyCredential.parseRequestOptionsFromJSON === 'function'
    );
}

/** Asks the authenticator for a new passkey and returns its answer as JSON for the server. */
export async function createPasskey(options: {
    publicKey: PublicKeyCredentialCreationOptionsJSON;
}): Promise<RequestPayload> {
    const publicKey = PublicKeyCredential.parseCreationOptionsFromJSON(options.publicKey);
    const credential = (await navigator.credentials.create({ publicKey })) as PublicKeyCredential;
    // JSON.stringify calls the credential's toJSON(), so the answer posts as plain JSON.
    return JSON.parse(JSON.stringify(credential));
}

/** Asks the authenticator to sign the challenge with a passkey and returns its answer as JSON. */
export async function getPasskey(options: {
    publicKey: PublicKeyCredentialRequestOptionsJSON;
}): Promise<RequestPayload> {
    const publicKey = PublicKeyCredential.parseRequestOptionsFromJSON(options.publicKey);
    const credential = (await navigator.credentials.get({ publicKey })) as PublicKeyCredential;
    return JSON.parse(JSON.stringify(credential));
}
