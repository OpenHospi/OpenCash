// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';

import { expect, test } from 'vite-plus/test';

// NOTE: WCAG 2.2 SC 4.1.2: a Button rendered as another element keeps role=button, so a navigation
// is a Link or an anchor styled with buttonVariants, never <Button nativeButton={false}>.
test('no Button renders as another element', () => {
    const root = path.join(import.meta.dirname);
    const offending = readdirSync(root, { recursive: true, encoding: 'utf8' })
        .filter((file) => file.endsWith('.tsx'))
        .filter((file) => /nativeButton=\{false\}/.test(readFileSync(path.join(root, file), 'utf8')));

    expect(offending).toEqual([]);
});
