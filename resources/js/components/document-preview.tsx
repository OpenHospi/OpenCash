// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { DownloadIcon } from 'lucide-react';

import { Button } from '@/components/ui/button';
import { useMessages } from '@/lang';

/** A kept document: its id, the name it was uploaded with and its number of preview pages. */
export interface DocumentFile {
    id: number;
    name: string;
    pages: number;
}

/**
 * Shows the pages of a document as the images the server drew of them, so no file of an uploader
 * runs in the browser (docs/ARCHITECTURE.md 4.10), with a link to download the file as it is kept.
 */
export function DocumentPreview({ document }: { document: DocumentFile }) {
    const t = useMessages();
    const d = t.documenten;

    return (
        <div className="flex flex-col gap-3">
            {Array.from({ length: document.pages }, (_, index) => index + 1).map((page) => (
                <img
                    key={page}
                    src={`/documenten/${document.id}/pagina/${page}`}
                    alt={document.pages === 1 ? d.preview(document.name) : d.page(document.name, page)}
                    loading="lazy"
                    className="w-full rounded-md border bg-white"
                />
            ))}
            <Button
                variant="outline"
                size="sm"
                className="self-start"
                nativeButton={false}
                render={<a href={`/documenten/${document.id}/bestand`} download />}
            >
                <DownloadIcon data-icon="inline-start" />
                {d.download}
            </Button>
        </div>
    );
}
