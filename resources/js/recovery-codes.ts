// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import type { Locale } from '@/lang';
import type { Messages } from '@/lang/nl';

/**
 * Returns the name and text of the file that keeps the recovery codes, made on the given day. A
 * signup makes the codes before the vereniging has a name, so then the file leaves that line out.
 */
export function recoveryCodesFile(
    t: Messages,
    locale: Locale,
    vereniging: string | null,
    codes: string[],
    today: Date,
) {
    const m = t.recoveryCodes;
    const iso = `${today.getFullYear()}-${String(today.getMonth() + 1).padStart(2, '0')}-${String(today.getDate()).padStart(2, '0')}`;
    const date = new Intl.DateTimeFormat(locale, { dateStyle: 'long' }).format(today);
    const text = [
        m.fileTitle,
        ...(vereniging ? [`${m.fileVereniging}: ${vereniging}`] : []),
        `${m.fileDate}: ${date}`,
        '',
        m.fileUse,
        '',
        ...codes,
        '',
    ].join('\n');

    return { name: m.fileName(iso), text };
}
