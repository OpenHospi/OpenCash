// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import {
    Pagination,
    PaginationContent,
    PaginationEllipsis,
    PaginationItem,
    PaginationLink,
    PaginationNext,
    PaginationPrevious,
} from '@/components/ui/pagination';

/** The place in a list the server paged. */
export interface PageOf {
    current: number;
    last: number;
    total: number;
}

/** The first, the last and the pages next to the current one, with a gap where pages are left out. */
function shown(current: number, last: number): (number | null)[] {
    const pages = [...new Set([1, current - 1, current, current + 1, last])]
        .filter((page) => page >= 1 && page <= last)
        .sort((a, b) => a - b);
    return pages.flatMap((page, index) => (index > 0 && page - pages[index - 1] > 1 ? [null, page] : [page]));
}

/** Links to the pages of a list, or nothing for a list of one page. */
export function PageLinks({ page, href }: { page: PageOf; href: (page: number) => string }) {
    if (page.last <= 1) {
        return null;
    }
    return (
        <Pagination className="mx-0 w-auto">
            <PaginationContent>
                {page.current > 1 && (
                    <PaginationItem>
                        <PaginationPrevious href={href(page.current - 1)} />
                    </PaginationItem>
                )}
                {shown(page.current, page.last).map((number, index) => (
                    <PaginationItem key={number ?? `gap-${index}`}>
                        {number === null ? (
                            <PaginationEllipsis />
                        ) : (
                            <PaginationLink href={href(number)} isActive={number === page.current}>
                                {number}
                            </PaginationLink>
                        )}
                    </PaginationItem>
                ))}
                {page.current < page.last && (
                    <PaginationItem>
                        <PaginationNext href={href(page.current + 1)} />
                    </PaginationItem>
                )}
            </PaginationContent>
        </Pagination>
    );
}
