// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { LandmarkIcon } from 'lucide-react';

import abnAmro from '../../images/vendor/bank-logos/abn-amro.ico?no-inline';
import asnBank from '../../images/vendor/bank-logos/asn-bank.png?no-inline';
import bunq from '../../images/vendor/bank-logos/bunq.svg?no-inline';
import ing from '../../images/vendor/bank-logos/ing.ico?no-inline';
import knab from '../../images/vendor/bank-logos/knab.ico?no-inline';
import rabobank from '../../images/vendor/bank-logos/rabobank.ico?no-inline';
import triodos from '../../images/vendor/bank-logos/triodos.svg?no-inline';

// Each bank's own published file (scripts/vendor/bank-logos.sh), served by OpenCash itself and
// never inlined, so the CSP's img-src 'self' holds. ASN Bank, SNS and RegioBank all serve ASN
// Bank's icon on their own sites.
const BANKS: Record<string, { name: string; logo: string }> = {
    ABNA: { name: 'ABN AMRO', logo: abnAmro },
    ASNB: { name: 'ASN Bank', logo: asnBank },
    BUNQ: { name: 'bunq', logo: bunq },
    INGB: { name: 'ING', logo: ing },
    KNAB: { name: 'Knab', logo: knab },
    RABO: { name: 'Rabobank', logo: rabobank },
    RBRB: { name: 'RegioBank', logo: asnBank },
    SNSB: { name: 'SNS', logo: asnBank },
    TRIO: { name: 'Triodos Bank', logo: triodos },
};

/**
 * Shows the logo of the bank that holds an account, picked by the bank code of its Dutch IBAN, on
 * a neutral tile so it reads in light and dark; an unknown bank gets the plain bank icon.
 */
export function BankLogo({ code }: { code: string | null }) {
    const bank = code === null ? undefined : BANKS[code];

    return (
        <span
            className={`inline-flex size-5 flex-none items-center justify-center rounded-sm ${
                bank ? 'bg-white ring-1 ring-border' : 'text-muted-foreground'
            }`}
        >
            {bank ? (
                <img src={bank.logo} alt={bank.name} title={bank.name} className="size-4" />
            ) : (
                <LandmarkIcon aria-hidden className="size-4" />
            )}
        </span>
    );
}
