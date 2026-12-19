// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { DownloadIcon } from 'lucide-react';

import { buttonVariants } from '@/components/ui/button';
import { useMessages } from '@/lang';

/** A kept document: its id, the name it was uploaded with, the address of each preview page and of the file. */
export interface DocumentFile {
    id: number;
    name: string;
    pages: string[];
    file: string;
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
            {document.pages.map((src, index) => (
                <img
                    key={src}
                    src={src}
                    alt={document.pages.length === 1 ? d.preview(document.name) : d.page(document.name, index + 1)}
                    loading="lazy"
                    className="w-full rounded-md border bg-white"
                />
            ))}
            <a
                href={document.file}
                download
                className={buttonVariants({ variant: 'outline', size: 'sm', className: 'self-start' })}
            >
                <DownloadIcon data-icon="inline-start" />
                {d.download}
            </a>
        </div>
    );
}
