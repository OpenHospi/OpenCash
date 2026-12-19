// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { LandmarkIcon, TriangleAlertIcon } from 'lucide-react';

import type { BankLine } from '@/components/bank-line-dialog';
import { useFormat, useMessages } from '@/lang';

/** The Congressus invoices a line collects or returns, with what the line differs from their sum. */
export function Collection({ collection }: { collection: NonNullable<BankLine['congressus']> }) {
    const v = useMessages().teVerwerken;
    const format = useFormat();
    const numbers = collection.invoices.map((invoice) => invoice.number).join(', ');

    return (
        <div className="flex flex-col gap-1">
            <div className="flex items-center gap-1">
                <LandmarkIcon className="size-4 shrink-0" aria-hidden />
                {collection.storno ? v.storno(numbers) : v.collection(numbers)}
            </div>
            {collection.difference !== 0 && (
                <div className="flex items-center gap-1 text-destructive">
                    <TriangleAlertIcon className="size-4 shrink-0" aria-hidden />
                    {v.collectionDifference(format.money(collection.difference))}
                </div>
            )}
        </div>
    );
}
