// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { usePage } from '@inertiajs/react';
import Markdown, { defaultUrlTransform, type Components } from 'react-markdown';
import remarkGfm from 'remark-gfm';

import { SiteLayout, repository, type Publisher } from '@/components/site';
import { Badge } from '@/components/ui/badge';
import { type Locale, useMessages } from '@/lang';

interface Props {
    publisher: Publisher;
    /** A legal text of the repository, read by the server from its own file. */
    text: { markdown: string; lang: Locale; folder: string; draft: boolean };
}

/**
 * Points a link relative to the repository file at that file on GitHub, so `belangenafweging.md`
 * in docs/legal/ opens there. Every other link goes through react-markdown's own scheme check.
 */
function repositoryLinks(folder: string) {
    return (url: string) =>
        /^[a-z][a-z0-9+.-]*:|^#|^\//i.test(url) ? defaultUrlTransform(url) : `${repository}/blob/main/${folder}${url}`;
}

/** Shows a legal text as its Markdown file in the repository reads, marked Concept while a draft. */
export default function Legal({ publisher, text }: Props) {
    const t = useMessages().site;
    const { locale } = usePage().props;
    const components: Components = {
        h1: ({ children }) => (
            <div className="not-prose mb-8 flex flex-col items-start gap-3">
                <h1 className="w-full text-3xl font-extrabold tracking-[-0.035em] hyphens-auto sm:text-5xl">
                    {children}
                </h1>
                {text.draft && (
                    <p className="flex flex-wrap items-center gap-2 text-muted-foreground" lang={locale}>
                        <Badge>{t.legal.draft}</Badge>
                        {t.legal.draftNote}
                    </p>
                )}
                {text.lang !== locale && (
                    <p className="text-muted-foreground" lang={locale}>
                        {t.legal.onlyIn[text.lang]}
                    </p>
                )}
            </div>
        ),
        table: ({ children }) => (
            <div className="overflow-x-auto" role="region" aria-label={t.legal.table} tabIndex={0}>
                <table>{children}</table>
            </div>
        ),
    };

    return (
        <SiteLayout publisher={publisher}>
            <article
                lang={text.lang}
                className="legal mx-auto flex max-w-3xl flex-col gap-4 px-6 py-14 break-words lg:py-20"
            >
                <Markdown
                    remarkPlugins={[remarkGfm]}
                    skipHtml
                    urlTransform={repositoryLinks(text.folder)}
                    components={components}
                >
                    {text.markdown}
                </Markdown>
            </article>
        </SiteLayout>
    );
}
