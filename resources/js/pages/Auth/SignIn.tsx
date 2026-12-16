// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { AuthFrame } from '@/components/auth-frame';
import { LoginForm } from '@/components/login-form';
import { useMessages } from '@/lang';

export default function SignIn() {
    const t = useMessages();

    return (
        <AuthFrame title={t.signIn.title}>
            <LoginForm />
        </AuthFrame>
    );
}
