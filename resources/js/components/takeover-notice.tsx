// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { usePage } from '@inertiajs/react';
import { CircleCheckIcon, TriangleAlertIcon } from 'lucide-react';
import { useState } from 'react';

import { FormDialog } from '@/components/form-dialog';
import { Alert, AlertAction, AlertDescription } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { useFormat, useMessages, validationMessage } from '@/lang';
import type { Messages } from '@/lang/nl';
import { useForm } from '@/lib/form';

/** An open takeover request a role holder may object to. */
export interface TakeoverAsk {
    name: string;
    boardRole: keyof Messages['signup']['roles'];
    requestedAt: string;
    until: string;
}

/**
 * Tells a role holder that a new bestuur asked for the administration, with the button that stops
 * the request before its 14 days to object end.
 */
export function TakeoverNotice({ ask }: { ask: TakeoverAsk | null }) {
    const t = useMessages();
    const o = t.takeover;
    const { dateTime } = useFormat();
    const page = usePage();
    const objected = page.flash.takeover === 'objected';
    const refused = page.props.errors.takeover;
    const [open, setOpen] = useState(false);
    const form = useForm({});

    if (objected) {
        return (
            <Alert role="status">
                <CircleCheckIcon />
                <AlertDescription>{o.objected}</AlertDescription>
            </Alert>
        );
    }
    if (!ask) return null;

    return (
        <Alert variant="destructive">
            <TriangleAlertIcon />
            <AlertDescription>
                <p>{o.notice(ask.name, t.signup.roles[ask.boardRole], dateTime(ask.until))}</p>
                {refused && <p>{validationMessage(t, refused)}</p>}
            </AlertDescription>
            <AlertAction>
                <FormDialog
                    open={open}
                    onOpenChange={setOpen}
                    trigger={
                        <Button size="sm" variant="destructive">
                            {o.object}
                        </Button>
                    }
                    title={o.objectTitle}
                    line={o.objectLine}
                    submit={o.object}
                    disabled={form.processing}
                    onSubmit={() => form.post('/overname/bezwaar', { onFinish: () => setOpen(false) })}
                />
            </AlertAction>
        </Alert>
    );
}
