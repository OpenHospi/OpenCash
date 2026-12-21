// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { FingerprintIcon } from 'lucide-react';

import { Spinner } from '@/components/ui/spinner';

/**
 * The icon of a passkey button: a spinner while the page hydrates, as the server cannot know the
 * browser's passkey support and the button waits for it.
 */
export function PasskeyIcon({ supported }: { supported: boolean | undefined }) {
    return supported === undefined ? <Spinner /> : <FingerprintIcon aria-hidden="true" />;
}
