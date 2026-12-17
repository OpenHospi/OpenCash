// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { execFileSync } from 'node:child_process';

/**
 * Builds the server binary once, before the workers start, and hands its path to the journeys in
 * OPENCASH_BIN, so a journey that runs a console command never starts a cargo build of its own.
 */
export default function globalSetup() {
    const messages = execFileSync('cargo', ['build', '--locked', '--quiet', '--message-format=json'], {
        encoding: 'utf8',
        maxBuffer: 256 * 1024 * 1024,
    });
    const binary = messages
        .split('\n')
        .filter((line) => line.startsWith('{'))
        .map((line) => JSON.parse(line) as { reason: string; target?: { name: string }; executable?: string | null })
        .find(
            (message) =>
                message.reason === 'compiler-artifact' && message.target?.name === 'opencash' && message.executable,
        )?.executable;
    if (!binary) throw new Error('cargo build named no opencash binary');
    process.env.OPENCASH_BIN = binary;
}
