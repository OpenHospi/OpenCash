// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Head } from '@inertiajs/react';

import { PageTitle, SiteLayout, Soon, type Publisher } from '@/components/site';
import { useMessages } from '@/lang';

/** Stands in for the signup while the OpenCash team has it closed. */
export default function SignupSoon({ publisher, signupsOpen }: { publisher: Publisher; signupsOpen: boolean }) {
    const t = useMessages().site;

    return (
        <SiteLayout publisher={publisher} signupsOpen={signupsOpen}>
            <Head title={t.signUp} />
            <PageTitle title={t.signUp} lead={t.signUpSoon}>
                <Soon />
            </PageTitle>
        </SiteLayout>
    );
}
