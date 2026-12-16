// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { Button } from '@base-ui/react/button';
import { Field } from '@base-ui/react/field';
import { Form as FieldErrors } from '@base-ui/react/form';
import { Form, Head, usePage } from '@inertiajs/react';

import { AccountSearch, type Account } from '@/components/AccountSearch';
import { AmountInput } from '@/components/AmountInput';
import { Message } from '@/components/Message';
import { useMessages, validationMessage } from '@/lang';

// Every shared component once, for the browser journeys (tests/e2e/components.spec.ts). The page is
// test data: it exists only in a `--mode e2e` build and its route only in the local environment.
export default function Components({ accounts }: { accounts: Account[] }) {
    const t = useMessages();
    const { locale } = usePage().props;
    const euros = new Intl.NumberFormat(locale, { style: 'currency', currency: 'EUR' });

    return (
        <>
            <Head title="Components" />
            <div className="flex max-w-2xl flex-col gap-6">
                <h1 className="text-2xl font-bold">Components</h1>
                <Message tone="info">Het boekjaar 2026 is open.</Message>
                <Message tone="success">Journaalpost geboekt.</Message>
                <Message tone="error">Debet en credit verschillen € 12,50.</Message>

                <Form action="/_fixtures/components" method="put">
                    {({ errors }) => (
                        <FieldErrors
                            render={<div />}
                            errors={Object.fromEntries(
                                Object.entries(errors).map(([field, key]) => [field, validationMessage(t, key)]),
                            )}
                            className="flex flex-col gap-4"
                        >
                            <Field.Root name="date" className="flex flex-col gap-1">
                                <Field.Label className="font-semibold">Datum</Field.Label>
                                <Field.Control type="date" required className="input" />
                                <Field.Error className="font-semibold" />
                            </Field.Root>
                            <AccountSearch name="account" label="Rekening" accounts={accounts} />
                            <AmountInput name="amount" label="Bedrag" />
                            <Button type="submit" className="btn self-start">
                                Boeken
                            </Button>
                        </FieldErrors>
                    )}
                </Form>

                <div role="region" aria-label="Grootboek" tabIndex={0} className="overflow-x-auto">
                    <table className="w-full">
                        <caption className="text-start font-semibold">Grootboek 1000 Kas</caption>
                        <thead>
                            <tr className="border-b">
                                <th scope="col">Datum</th>
                                <th scope="col">Omschrijving</th>
                                <th scope="col" className="num">
                                    Bedrag
                                </th>
                            </tr>
                        </thead>
                        <tbody>
                            <tr>
                                <td>2026-03-01</td>
                                <td>Contributie</td>
                                <td className="num">{euros.format(125000 / 100)}</td>
                            </tr>
                            <tr>
                                <td>2026-03-02</td>
                                <td>Drukwerk</td>
                                <td className="num">{euros.format(-1250 / 100)}</td>
                            </tr>
                        </tbody>
                    </table>
                </div>
            </div>
        </>
    );
}
