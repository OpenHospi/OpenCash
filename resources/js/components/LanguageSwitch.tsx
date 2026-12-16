// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { Form } from '@inertiajs/react';

import { Button } from '@/components/ui/button';

import { useMessages, validationMessage } from '@/lang';

/** Offers the other language of the interface; the choice holds for the session. */
export function LanguageSwitch() {
    const t = useMessages();

    return (
        <Form action="/language" method="put" options={{ preserveScroll: true }}>
            {({ errors }) => (
                <>
                    <input type="hidden" name="locale" value={t.language.other} />
                    <Button type="submit" variant="outline" lang={t.language.other}>
                        {t.language.switch}
                    </Button>
                    {errors.locale && <p role="alert">{validationMessage(t, errors.locale)}</p>}
                </>
            )}
        </Form>
    );
}
