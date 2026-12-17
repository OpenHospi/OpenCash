// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Fragment } from 'react';

/** Shows an e-mail address that may wrap after its @ and after each dot, and nowhere else. */
export function EmailAddress({ address }: { address: string }) {
    return (
        <span className="wrap-break-word">
            {address.split(/(?<=[@.])/).map((part, index) => (
                <Fragment key={index}>
                    {index > 0 && <wbr />}
                    {part}
                </Fragment>
            ))}
        </span>
    );
}
