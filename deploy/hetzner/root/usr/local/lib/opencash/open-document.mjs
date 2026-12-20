// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT
// Opens one file OpenCash sealed, to prove a restored data key still opens it, and prints
// nothing: exit 0 when it opens, 1 when it does not. Arguments: the sealed file and its record
// ("<vereniging>/documents/<id>/<file>"); stdin: the data key, base64, as Transit unwraps it.
// The format is OpenCash's: a format byte 1, a 96-bit nonce, the ciphertext and a 128-bit tag,
// under the first 256 bits of the data key, with the format byte and the record as associated
// data. NOTE: NIST SP 800-38D 7.2: the tag check covers the associated data.
import fs from 'node:fs';
import crypto from 'node:crypto';

const [path, record] = process.argv.slice(2);
const key = Buffer.from(fs.readFileSync(0, 'utf8'), 'base64').subarray(0, 32);
const sealed = fs.readFileSync(path);
if (key.length !== 32 || sealed.length < 29 || sealed[0] !== 1) {
    process.exit(1);
}
try {
    const open = crypto.createDecipheriv('aes-256-gcm', key, sealed.subarray(1, 13));
    open.setAAD(Buffer.concat([Buffer.from([1]), Buffer.from(record)]));
    open.setAuthTag(sealed.subarray(sealed.length - 16));
    open.update(sealed.subarray(13, sealed.length - 16));
    open.final();
} catch {
    process.exit(1);
}
