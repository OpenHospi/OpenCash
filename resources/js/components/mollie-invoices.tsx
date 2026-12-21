// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router } from '@inertiajs/react';
import { CircleCheckIcon, TriangleAlertIcon } from 'lucide-react';

import type { BankChoices } from '@/components/bank-line-dialog';
import { BookCosts, type CostCoding } from '@/components/mollie-settlements';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { useFormat, useMessages } from '@/lang';

/** A Mollie invoice whose btw waits to be deducted, with the cost account OpenCash proposes. */
export interface MollieInvoice extends CostCoding {
    id: number;
    on: string;
    reference: string;
    btw: number;
    gross: number;
}

/** A movement on the Mollie balance OpenCash does not book. */
export interface MollieRefusedMovement {
    id: number;
    on: string;
    kind: string;
    cents: number;
}

/**
 * Mollie's invoices whose btw waits; the penningmeester moves each invoice's btw from the costs to
 * the voorbelasting on the invoice date (docs/ARCHITECTURE.md 5.1).
 */
export function MollieInvoices({
    invoices,
    canBook,
    ...choices
}: { invoices: MollieInvoice[]; canBook: boolean } & BankChoices) {
    const v = useMessages().teVerwerken;
    const format = useFormat();

    return (
        <Card>
            <CardHeader>
                <CardTitle>
                    <h2>{v.mollieInvoices}</h2>
                </CardTitle>
            </CardHeader>
            <CardContent>
                <ul className="divide-y">
                    {invoices.map((invoice) => (
                        <li key={invoice.id} className="flex flex-wrap items-center gap-x-4 gap-y-2 py-2 text-sm">
                            <div className="min-w-0 flex-1">
                                <div className="font-medium">
                                    {v.mollieInvoiceOn(invoice.reference, format.date(invoice.on))}
                                </div>
                                <div className="text-muted-foreground tabular-nums">
                                    {v.mollieInvoiceFigures(format.money(invoice.gross), format.money(invoice.btw))}
                                </div>
                            </div>
                            {canBook && (
                                <BookCosts
                                    coding={invoice}
                                    url={`/te-verwerken/mollie-facturen/${invoice.id}`}
                                    title={v.mollieInvoiceBook(invoice.reference)}
                                    line={`${v.settlementBtw}: ${format.money(invoice.btw)}`}
                                    submit={v.mollieInvoiceConfirm}
                                    {...choices}
                                />
                            )}
                        </li>
                    ))}
                </ul>
            </CardContent>
        </Card>
    );
}

/** The Mollie movements OpenCash does not book, until the penningmeester marks each handled. */
export function MollieRefused({ movements, canBook }: { movements: MollieRefusedMovement[]; canBook: boolean }) {
    const v = useMessages().teVerwerken;
    const format = useFormat();

    return (
        <Alert variant={canBook ? 'attention' : 'default'}>
            <TriangleAlertIcon />
            <AlertTitle>{v.mollieRefused}</AlertTitle>
            <AlertDescription>
                <ul className="w-full divide-y">
                    {movements.map((movement) => (
                        <li key={movement.id} className="flex flex-wrap items-center gap-x-4 gap-y-1 py-1">
                            <span className="tabular-nums">{format.date(movement.on)}</span>
                            <span className="min-w-0 flex-1 font-mono">{movement.kind}</span>
                            <span className="tabular-nums">{format.money(movement.cents)}</span>
                            {canBook && (
                                <Button
                                    size="sm"
                                    variant="outline"
                                    onClick={() =>
                                        router.post(
                                            `/te-verwerken/mollie-bewegingen/${movement.id}`,
                                            {},
                                            { preserveScroll: true },
                                        )
                                    }
                                >
                                    <CircleCheckIcon data-icon="inline-start" />
                                    {v.mollieHandled}
                                </Button>
                            )}
                        </li>
                    ))}
                </ul>
            </AlertDescription>
        </Alert>
    );
}
