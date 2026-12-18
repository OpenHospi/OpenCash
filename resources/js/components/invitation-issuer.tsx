// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Form } from '@inertiajs/react';

import { Button } from '@/components/ui/button';
import { useMessages } from '@/lang';

/** The vereniging's issuer an invitation may be accepted through, and the signed address to post. */
export type InvitationIssuer = { kind: 'congressus' | 'generic'; action: string };

/** Accepts an invitation through the vereniging's issuer, which links its account to the invited one. */
export function InvitationIssuerButton({ issuer }: { issuer: InvitationIssuer }) {
    const t = useMessages().invitationIssuer;

    return (
        <Form action={issuer.action} method="post" className="flex flex-col gap-4">
            <div className="flex items-center gap-3 text-sm text-muted-foreground">
                <span className="h-px flex-1 bg-border" />
                {t.or}
                <span className="h-px flex-1 bg-border" />
            </div>
            <Button type="submit" variant="outline" className="w-full">
                {issuer.kind === 'congressus' ? t.congressus : t.generic}
            </Button>
        </Form>
    );
}
