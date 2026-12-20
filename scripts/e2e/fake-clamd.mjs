// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT
// A clamd stand-in for the Playwright journeys (scripts/e2e/serve.sh): it answers the INSTREAM
// command of the ClamAV 1.5 clamd protocol and passes every stream, so the journeys upload as
// they would on a server with clamd. The Rust tests use their own fake (src/testing.rs).
//
// Usage: node scripts/e2e/fake-clamd.mjs <socket path>
import { rmSync } from 'node:fs';
import { createServer } from 'node:net';

const path = process.argv[2];
if (!path) {
    throw new Error('usage: node scripts/e2e/fake-clamd.mjs <socket path>');
}
rmSync(path, { force: true });

createServer((socket) => {
    let buffer = Buffer.alloc(0);
    let command = false;
    socket.on('data', (data) => {
        buffer = Buffer.concat([buffer, data]);
        if (!command) {
            if (buffer.length < 10) return;
            command = true;
            buffer = buffer.subarray(10);
        }
        while (buffer.length >= 4) {
            const length = buffer.readUInt32BE(0);
            if (length === 0) {
                socket.end('stream: OK\0');
                return;
            }
            if (buffer.length < 4 + length) return;
            buffer = buffer.subarray(4 + length);
        }
    });
}).listen(path);
