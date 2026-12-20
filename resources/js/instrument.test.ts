// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from 'vite-plus/test';

import { withoutText } from './instrument';

test('an error reaches Sentry with its type and frames and without its text', () => {
    const event = withoutText({
        type: undefined,
        message: 'Jan Jansen <jan@example.test>',
        logentry: { message: 'NL05TEST0417164300' },
        exception: {
            values: [
                {
                    type: 'SyntaxError',
                    value: '"{"naam":"Jan Jansen","bedrag":"€ 1.234,56"}" is not valid JSON',
                    stacktrace: { frames: [{ filename: 'resources/js/app.tsx', lineno: 1 }] },
                },
            ],
        },
    });

    expect(event.exception?.values?.[0].type).toBe('SyntaxError');
    expect(event.exception?.values?.[0].stacktrace?.frames).toHaveLength(1);
    const sent = JSON.stringify(event);
    for (const keptOut of ['Jan Jansen', 'jan@example.test', 'NL05TEST0417164300', '1.234,56', 'naam']) {
        expect(sent).not.toContain(keptOut);
    }
});
