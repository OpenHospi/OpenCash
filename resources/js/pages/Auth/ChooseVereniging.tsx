// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, router } from '@inertiajs/react';
import { ChevronRightIcon } from 'lucide-react';

import { AuthFrame } from '@/components/auth-frame';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { useMessages } from '@/lang';

interface Choice {
    id: number;
    name: string;
}

/** Lets an address with an account at more than one vereniging pick where to sign in. */
export default function ChooseVereniging({ verenigingen }: { verenigingen: Choice[] }) {
    const t = useMessages();

    return (
        <AuthFrame title={t.signIn.chooseTitle}>
            <Card>
                <CardHeader className="text-center">
                    <CardTitle className="text-xl">
                        <h1>{t.signIn.chooseTitle}</h1>
                    </CardTitle>
                </CardHeader>
                <CardContent>
                    <ul className="flex flex-col gap-2">
                        {verenigingen.map((vereniging) => (
                            <li key={vereniging.id}>
                                <button
                                    type="button"
                                    className="flex w-full items-center justify-between rounded-md border px-4 py-3 text-left hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
                                    onClick={() => router.post('/sign-in/vereniging', { vereniging: vereniging.id })}
                                >
                                    {vereniging.name}
                                    <ChevronRightIcon className="size-4 text-muted-foreground" aria-hidden />
                                </button>
                            </li>
                        ))}
                    </ul>
                </CardContent>
            </Card>
            <Link href="/sign-in" className="self-center text-sm underline underline-offset-4">
                {t.passkey.other}
            </Link>
        </AuthFrame>
    );
}
