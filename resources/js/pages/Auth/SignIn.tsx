// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { AuthFrame } from '@/components/auth-frame';
import { LoginForm } from '@/components/login-form';
import { useMessages } from '@/lang';

/** Asks for the e-mail address, and offers the browser's passkeys in its autofill. */
export default function SignIn({ options }: { options: { publicKey: PublicKeyCredentialRequestOptionsJSON } }) {
    const t = useMessages();

    return (
        <AuthFrame title={t.signIn.title}>
            <LoginForm options={options} />
        </AuthFrame>
    );
}
