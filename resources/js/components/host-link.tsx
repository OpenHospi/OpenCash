// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

/** Where links to the public site and to the app start: empty on its own host, its URL elsewhere. */
export function useHosts() {
    return usePage().props.hosts;
}

interface Props {
    href: string;
    className?: string;
    children: ReactNode;
    onClick?: () => void;
    'aria-current'?: 'page';
    'aria-label'?: string;
}

/** An Inertia visit on this host; a full page load to another host, which Inertia cannot visit. */
export function HostLink({ href, ...props }: Props) {
    return href.startsWith('/') ? <Link href={href} {...props} /> : <a href={href} {...props} />;
}
