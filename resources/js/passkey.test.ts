// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { afterEach, beforeEach, describe, expect, test, vi } from 'vite-plus/test';

vi.mock('@inertiajs/react', () => ({ router: { on: () => () => undefined } }));

// The module keeps the open request, so each test loads it afresh.
let { createPasskey, failureOf, getPasskey, holdsPasskeyChallenge } = await import('./passkey');

const creation = { publicKey: { timeout: 1000 } } as never;
const request = { publicKey: { timeout: 1000 } } as never;
const credential = { toJSON: () => ({ id: 'abc' }) };

/** A browser whose `get` and `create` run `answer`, which sees the request's signal. */
function browser(answer: (options: { signal: AbortSignal; mediation?: string }) => Promise<unknown>) {
    const calls: string[] = [];
    vi.stubGlobal('PublicKeyCredential', {
        parseCreationOptionsFromJSON: (options: unknown) => options,
        parseRequestOptionsFromJSON: (options: unknown) => options,
    });
    vi.stubGlobal('navigator', {
        credentials: {
            create: (options: { signal: AbortSignal }) => {
                calls.push('create');
                return answer(options);
            },
            get: (options: { signal: AbortSignal; mediation?: string }) => {
                calls.push(options.mediation ?? 'modal');
                return answer(options);
            },
        },
    });
    return calls;
}

/** Waits until `signal` aborts, then settles `after` milliseconds later, as a browser lets go. */
const lettingGo = (signal: AbortSignal, after: number) =>
    new Promise((_, reject) =>
        signal.addEventListener('abort', () => setTimeout(() => reject(signal.reason), after), { once: true }),
    );

beforeEach(async () => {
    vi.useFakeTimers();
    vi.resetModules();
    ({ createPasskey, failureOf, getPasskey, holdsPasskeyChallenge } = await import('./passkey'));
});
afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
});

describe('failureOf', () => {
    test.each([
        ['NotAllowedError', 'cancelled'],
        ['AbortError', 'cancelled'],
        ['InvalidStateError', 'exists'],
        ['NotSupportedError', 'device'],
        ['ConstraintError', 'device'],
        ['SecurityError', 'insecure'],
        ['TimeoutError', 'timedOut'],
    ])('reads %s as %s', (name, failure) => {
        expect(failureOf(new DOMException('', name))).toBe(failure);
    });

    test('reads options the browser cannot parse as invalid', () => {
        expect(failureOf(new TypeError('bad'))).toBe('invalid');
    });
});

describe('the ceremony', () => {
    test('returns the credential as JSON', async () => {
        browser(async () => credential);
        await expect(createPasskey(creation)).resolves.toEqual({ id: 'abc' });
    });

    test('rejects a request that ends without a credential', async () => {
        browser(async () => null);
        await expect(getPasskey(request)).rejects.toMatchObject({ name: 'NotAllowedError' });
    });

    test('starts at once, in the task of the click, when no request is open', () => {
        const calls = browser(() => new Promise(() => undefined));
        void createPasskey(creation).catch(() => undefined);
        expect(calls).toEqual(['create']);
    });

    test('starts after the open request let go of the authenticator', async () => {
        const calls = browser(({ signal, mediation }) =>
            mediation === 'conditional' ? lettingGo(signal, 300) : Promise.resolve(credential),
        );
        const autofill = getPasskey(request, { conditional: true }).catch((error: unknown) => error);
        const prompt = getPasskey(request);
        expect(calls).toEqual(['conditional']);
        await vi.advanceTimersByTimeAsync(299);
        expect(calls).toEqual(['conditional']);
        await vi.advanceTimersByTimeAsync(1);
        await expect(prompt).resolves.toEqual({ id: 'abc' });
        expect(calls).toEqual(['conditional', 'modal']);
        expect(await autofill).toMatchObject({ name: 'AbortError' });
    });

    test('starts after a second when the open request never lets go', async () => {
        const calls = browser(({ mediation }) =>
            mediation === 'conditional' ? new Promise(() => undefined) : Promise.resolve(credential),
        );
        void getPasskey(request, { conditional: true }).catch(() => undefined);
        const prompt = getPasskey(request);
        await vi.advanceTimersByTimeAsync(1000);
        await expect(prompt).resolves.toEqual({ id: 'abc' });
        expect(calls).toEqual(['conditional', 'modal']);
    });

    test('never lets the autofill end a prompt the user opened', async () => {
        const calls = browser(() => new Promise(() => undefined));
        void getPasskey(request).catch(() => undefined);
        await expect(getPasskey(request, { conditional: true })).rejects.toMatchObject({ name: 'AbortError' });
        expect(calls).toEqual(['modal']);
    });

    test('ends a request that never settles after its timeout', async () => {
        browser(() => new Promise(() => undefined));
        const prompt = createPasskey(creation).catch((error: unknown) => error);
        await vi.advanceTimersByTimeAsync(6000);
        expect(failureOf(await prompt)).toBe('timedOut');
    });

    test('ends when the page aborts it', async () => {
        browser(({ signal }) => lettingGo(signal, 0));
        const leaving = new AbortController();
        const prompt = createPasskey(creation, leaving.signal).catch((error: unknown) => error);
        leaving.abort();
        await vi.advanceTimersByTimeAsync(0);
        expect(await prompt).toMatchObject({ name: 'AbortError' });
    });
});

test('finds the WebAuthn options among page props', () => {
    expect(holdsPasskeyChallenge({ options: { publicKey: {} }, name: 'x' })).toBe(true);
    expect(holdsPasskeyChallenge({ confirm: null, name: 'x' })).toBe(false);
});
