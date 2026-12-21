// SPDX-FileCopyrightText: shadcn
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Head, Link, usePage } from '@inertiajs/react';
import { EyeIcon, InfoIcon } from 'lucide-react';
import { Fragment, type ReactNode } from 'react';

import {
    Breadcrumb,
    BreadcrumbItem,
    BreadcrumbLink,
    BreadcrumbList,
    BreadcrumbPage,
    BreadcrumbSeparator,
} from '@/components/ui/breadcrumb';
import type { Shell } from '@/components/app-sidebar';
import { BoekjaarMenu, BoekjaarNotice } from '@/components/boekjaar-menu';
import { HintBadge } from '@/components/hint';
import { ReviewAnswer } from '@/components/review-answer';
import { Alert, AlertAction, AlertDescription } from '@/components/ui/alert';
import { buttonVariants } from '@/components/ui/button';
import { Separator } from '@/components/ui/separator';
import { SidebarTrigger } from '@/components/ui/sidebar';
import { useFormat, useMessages } from '@/lang';

/** Names a step above the page in the breadcrumb; a group without a page of its own has no `href`. */
export interface Crumb {
    label: string;
    href?: string;
}

interface Props {
    title: string;
    crumbs?: Crumb[];
    /** The page's own name at the end of the breadcrumb, when it is not its title. */
    here?: string;
    /** The page's actions, at the right of its title: one primary button and at most one menu. */
    action?: ReactNode;
    /** At most one short line under the title. */
    line?: ReactNode;
    /** The selects that pick what the page shows (a version, a tijdvak), in one row under the title. */
    filters?: ReactNode;
    /** The title names a person, so a problem report masks it with the rest of the page. */
    personal?: boolean;
    children: ReactNode;
}

// The top bar of shadcn/ui block sidebar-07 (trigger, separator, breadcrumb), then the page's
// header with its actions and its content.
export function Page({ title, crumbs = [], here = title, action, line, filters, personal = false, children }: Props) {
    const t = useMessages();
    const { date } = useFormat();
    const { banner, readOnly, boekjaar } = usePage<{ shell: Shell }>().props.shell;
    const bannerText =
        banner &&
        (banner.kind === 'suspended'
            ? t.banner.suspended
            : banner.kind === 'rejected'
              ? t.banner.rejected(date(banner.date))
              : banner.kind === 'objection'
                ? t.banner.objection(date(banner.date))
                : banner.kind === 'readonly'
                  ? t.banner.readonly(date(banner.date))
                  : banner.kind === 'leaving'
                    ? t.banner.leaving(date(banner.date))
                    : t.banner[banner.kind]);
    const reason =
        banner?.kind === 'suspended'
            ? banner.reason
            : (banner?.kind === 'rejected' || banner?.kind === 'objection') && banner.reason
              ? t.admin.reasons[banner.reason]
              : null;
    const question = banner?.kind === 'pending' ? banner.question : null;
    const exporting =
        banner?.kind === 'readonly' ||
        banner?.kind === 'leaving' ||
        banner?.kind === 'suspended' ||
        banner?.kind === 'rejected' ||
        banner?.kind === 'objection';
    const answering = question && !question.answered && question.canAnswer ? question : null;
    const extract = banner?.kind === 'pending' && banner.extract;

    return (
        <>
            <Head title={title} />
            <header className="sticky top-0 z-10 flex h-16 shrink-0 items-center gap-2 border-b bg-background px-4 transition-[width,height] ease-linear group-has-data-[collapsible=icon]/sidebar-wrapper:h-12">
                <SidebarTrigger className="-ml-1" />
                <Separator orientation="vertical" className="mr-2 data-vertical:h-4 data-vertical:self-auto" />
                <Breadcrumb className="min-w-0 flex-1" data-feedback-safe={!personal || undefined}>
                    <BreadcrumbList>
                        {crumbs.map((crumb) => (
                            <Fragment key={crumb.label}>
                                <BreadcrumbItem className="hidden md:block">
                                    {crumb.href ? (
                                        <BreadcrumbLink render={<Link href={crumb.href} />}>
                                            {crumb.label}
                                        </BreadcrumbLink>
                                    ) : (
                                        crumb.label
                                    )}
                                </BreadcrumbItem>
                                <BreadcrumbSeparator className="hidden md:block" />
                            </Fragment>
                        ))}
                        <BreadcrumbItem>
                            <BreadcrumbPage className="truncate">{here}</BreadcrumbPage>
                        </BreadcrumbItem>
                    </BreadcrumbList>
                </Breadcrumb>
                {boekjaar && <BoekjaarMenu choice={boekjaar} />}
            </header>
            <div className="flex min-w-0 flex-1 flex-col gap-6 p-4 *:min-w-0 md:p-6">
                {boekjaar && <BoekjaarNotice choice={boekjaar} />}
                {banner && (
                    <Alert variant={answering || extract || exporting ? 'attention' : 'default'}>
                        <InfoIcon />
                        <AlertDescription>
                            {bannerText}
                            {reason && (
                                <span className="mt-1 block">
                                    {t.banner.reason} {reason}
                                </span>
                            )}
                            {question && (
                                <span className="mt-2 block">
                                    <span className="font-medium text-foreground">{t.banner.question}</span>{' '}
                                    <span className="whitespace-pre-line">{question.text}</span>
                                </span>
                            )}
                            {question && (
                                <span role="status" className="mt-1 block empty:hidden">
                                    {question.answered && t.banner.answered}
                                </span>
                            )}
                        </AlertDescription>
                        {(answering || extract || exporting) && (
                            <AlertAction className="flex flex-wrap gap-2">
                                {answering && <ReviewAnswer question={answering} />}
                                {extract && (
                                    <Link
                                        href="/home#kvk-uittreksel"
                                        className={buttonVariants({ size: 'sm', variant: 'outline' })}
                                    >
                                        {t.banner.extract}
                                    </Link>
                                )}
                                {exporting && (
                                    <Link
                                        href="/settings/export"
                                        className={buttonVariants({ size: 'sm', variant: 'outline' })}
                                    >
                                        {t.banner.export}
                                    </Link>
                                )}
                            </AlertAction>
                        )}
                    </Alert>
                )}
                <PageHeader
                    title={title}
                    personal={personal}
                    line={line}
                    badge={
                        readOnly && (
                            <HintBadge icon={EyeIcon} label={t.common.readOnly} text={t.common.readOnlyWhy[readOnly]} />
                        )
                    }
                    actions={action}
                />
                {filters && <div className="flex flex-wrap items-center gap-x-6 gap-y-3">{filters}</div>}
                {children}
            </div>
        </>
    );
}

/**
 * The title of a page or a settings section with its actions on the same line, aligned right; on a
 * narrow screen the actions wrap below the title.
 */
export function PageHeader({
    title,
    line,
    badge,
    actions,
    level = 1,
    personal = false,
}: {
    title: string;
    line?: ReactNode;
    badge?: ReactNode;
    actions?: ReactNode;
    level?: 1 | 2;
    personal?: boolean;
}) {
    const Heading = level === 1 ? 'h1' : 'h2';

    return (
        <div className="flex flex-wrap items-center justify-between gap-4">
            <div className="flex min-w-0 flex-col gap-1">
                <div className="flex flex-wrap items-center gap-2">
                    <Heading
                        className={level === 1 ? 'text-2xl font-semibold tracking-tight' : 'text-lg font-medium'}
                        data-feedback-safe={!personal || undefined}
                    >
                        {title}
                    </Heading>
                    {badge}
                </div>
                {line && <p className="text-muted-foreground">{line}</p>}
            </div>
            {actions && <div className="flex flex-wrap items-center gap-2">{actions}</div>}
        </div>
    );
}
