// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, usePage } from '@inertiajs/react';
import { ArrowRightIcon, MenuIcon, type LucideIcon } from 'lucide-react';
import { useState, type ReactNode } from 'react';

import mark from '../../../assets/brand/opencash-mark.svg';
import { HostLink, useHosts } from '@/components/host-link';
import { LanguageSwitch } from '@/components/LanguageSwitch';
import { Badge } from '@/components/ui/badge';
import { Button, buttonVariants } from '@/components/ui/button';
import { Sheet, SheetContent, SheetFooter, SheetHeader, SheetTitle, SheetTrigger } from '@/components/ui/sheet';
import { useMessages } from '@/lang';

export const repository = 'https://github.com/OpenHospi/OpenCash';

/** The stichting behind OpenCash as the server configures it; an empty detail is `null`. */
export interface Publisher {
    name: string | null;
    kvk: string | null;
    address: string | null;
    email: string | null;
}

/**
 * The open ring of assets/brand/README.md, drawn in the theme's tokens; `stroke` swaps the cobalt for
 * another token, such as `currentColor` on a cobalt surface. A faint background motif leaves out the
 * bars, whose coral would read as pink at low opacity.
 */
export function Ring({
    className,
    stroke = 'var(--oc-primary)',
    bars = true,
}: {
    className: string;
    stroke?: string;
    bars?: boolean;
}) {
    return (
        <svg viewBox="0 0 48 48" aria-hidden="true" className={className}>
            <path
                d="M35.5 14.4A15 15 0 1 0 35.5 33.6"
                pathLength={1}
                fill="none"
                stroke={stroke}
                strokeWidth="8"
                strokeLinecap="round"
            />
            {bars && (
                <>
                    <rect x="3" y="18" width="23" height="4.5" rx="2.25" fill="var(--oc-accent)" />
                    <rect x="3" y="25.5" width="23" height="4.5" rx="2.25" fill="var(--oc-accent)" />
                </>
            )}
        </svg>
    );
}

/** A screenshot of the app in one theme each; the page shows the one of its own theme. */
export interface Screenshot {
    light: string;
    dark: string;
    lightSmall?: string;
    darkSmall?: string;
    width: number;
    height: number;
}

/**
 * Frames a screenshot as a window of the app, with the image of the active theme; a phone's screen
 * goes without the window's title bar. A shot below the fold loads as it scrolls near, so the
 * browser never fetches the other theme's image.
 */
export function Shot({
    shot,
    alt,
    phone = false,
    eager = false,
    className = '',
}: {
    shot: Screenshot;
    alt: string;
    phone?: boolean;
    eager?: boolean;
    className?: string;
}) {
    const { light, dark, lightSmall, darkSmall, width, height } = shot;
    const image = {
        alt,
        width,
        height,
        loading: eager ? 'eager' : 'lazy',
        // On a phone the 720 px version is sharp at twice the shot's width; a desktop gets the large one.
        sizes: '(min-width: 1024px) 60vw, 50vw',
    } as const;
    const srcSet = (small: string | undefined, large: string) => small && `${small} 720w, ${large} ${width}w`;
    return (
        <figure
            className={`overflow-hidden rounded-xl border bg-card shadow-2xl shadow-primary/15 ring-1 ring-foreground/5 ${className}`}
        >
            {!phone && (
                <div aria-hidden="true" className="flex gap-1.5 border-b bg-secondary px-3 py-2.5">
                    {[0, 1, 2].map((dot) => (
                        <span key={dot} className="size-2.5 rounded-full bg-foreground/15" />
                    ))}
                </div>
            )}
            <img
                {...image}
                src={light}
                srcSet={srcSet(lightSmall, light)}
                className="block h-auto w-full dark:hidden"
            />
            <img {...image} src={dark} srcSet={srcSet(darkSmall, dark)} className="hidden h-auto w-full dark:block" />
        </figure>
    );
}

const panels = {
    tint: 'bg-muted',
    cobalt: 'bg-primary',
    coral: 'bg-brand-accent',
};

/**
 * Sets a screenshot on a brand-colour panel; the window runs off the panel's right and bottom edge,
 * so the panel shows the top left of the screen.
 */
export function ShotPanel({ shot, alt, tone }: { shot: Screenshot; alt: string; tone: keyof typeof panels }) {
    return (
        <div className={`site-reveal relative overflow-hidden rounded-3xl ${panels[tone]}`}>
            <div className="relative pt-10 pl-10 sm:pt-14 sm:pl-14">
                <Shot shot={shot} alt={alt} className="w-[125%] max-w-none rounded-b-none" />
            </div>
        </div>
    );
}

export function IconTile({ icon: Icon }: { icon: LucideIcon }) {
    return (
        <span className="flex size-11 shrink-0 items-center justify-center rounded-lg bg-muted text-primary">
            <Icon className="size-5" aria-hidden="true" />
        </span>
    );
}

/** Marks planned work, which the site never shows as built. */
export function Soon() {
    const t = useMessages();
    return <Badge variant="secondary">{t.site.soon}</Badge>;
}

/** Sends whoever wants to donate to the contact page; `onAccent` styles the link for a coral card. */
export function Donate({ onAccent = false }: { onAccent?: boolean }) {
    const [question, contact] = useMessages().site.donate;
    const tone = onAccent ? 'focus-visible:ring-on-brand-accent/50' : 'text-primary focus-visible:ring-ring/50';
    return (
        <p className="font-semibold">
            {question}{' '}
            <Link
                href="/contact"
                className={`rounded-sm underline underline-offset-4 outline-none focus-visible:ring-3 ${tone}`}
            >
                {contact}
            </Link>
        </p>
    );
}

/**
 * Links to the signup as the one primary button while the OpenCash team has it open; otherwise
 * marks it as coming, linking nowhere.
 */
export function SignUp({
    open,
    size = 'lg',
    className = '',
    onNavigate,
}: {
    open: boolean;
    size?: 'default' | 'lg';
    className?: string;
    onNavigate?: () => void;
}) {
    const t = useMessages();
    const hosts = useHosts();
    if (open) {
        return (
            <HostLink
                href={`${hosts.app}/aanmelden`}
                className={buttonVariants({ size, className: `px-4 ${className}` })}
                onClick={onNavigate}
            >
                {t.site.signUp}
                <ArrowRightIcon data-icon="inline-end" aria-hidden="true" />
            </HostLink>
        );
    }
    return (
        <p
            className={`inline-flex min-h-10 items-center gap-2 rounded-md border border-dashed border-input px-4 py-1 text-sm font-medium ${className}`}
        >
            {t.site.signUp}
            <Soon />
        </p>
    );
}

export function Section({
    id,
    title,
    children,
    className,
}: {
    id: string;
    title: string;
    children: ReactNode;
    className?: string;
}) {
    return (
        <section aria-labelledby={id} className={className}>
            <div className="mx-auto flex max-w-6xl flex-col gap-10 px-6 py-20 lg:py-24">
                <h2 id={id} className="text-3xl font-extrabold tracking-tight text-balance sm:text-4xl">
                    {title}
                </h2>
                {children}
            </div>
        </section>
    );
}

/** The heading of a page below the home page, with an optional lead line. */
export function PageTitle({ title, lead, children }: { title: string; lead?: string; children?: ReactNode }) {
    return (
        <div className="relative overflow-hidden border-b bg-linear-to-b from-muted to-secondary">
            <Ring className="site-draw pointer-events-none absolute top-1/2 right-[8%] hidden size-40 -translate-y-1/2 md:block" />
            <div className="site-rise relative mx-auto flex max-w-6xl flex-col items-start gap-4 px-6 py-14 lg:py-20">
                <h1 className="w-full text-4xl font-extrabold tracking-[-0.035em] text-balance hyphens-auto sm:text-5xl">
                    {title}
                </h1>
                {lead && <p className="max-w-2xl text-lg text-muted-foreground sm:text-xl">{lead}</p>}
                {children}
            </div>
        </div>
    );
}

const link =
    'rounded-sm underline-offset-4 outline-none hover:underline focus-visible:ring-3 focus-visible:ring-ring/50';

function FooterColumn({ title, links }: { title: string; links: { href: string; label: string }[] }) {
    return (
        <div className="flex flex-col gap-3">
            <h2 className="text-sm font-bold text-foreground">{title}</h2>
            <ul className="flex flex-col gap-2">
                {links.map(({ href, label }) => (
                    <li key={href + label}>
                        <HostLink href={href} className={`inline-block py-0.5 ${link}`}>
                            {label}
                        </HostLink>
                    </li>
                ))}
            </ul>
        </div>
    );
}

/** Lists the site menu, marking the current page. */
function MenuLinks({
    menu,
    path,
    className,
    linkClassName = '',
    onNavigate,
}: {
    menu: { href: string; label: string }[];
    path: string;
    className: string;
    linkClassName?: string;
    onNavigate?: () => void;
}) {
    return (
        <ul className={className}>
            {menu.map(({ href, label }) => (
                <li key={href}>
                    <HostLink
                        href={href}
                        aria-current={path === href ? 'page' : undefined}
                        onClick={onNavigate}
                        className={buttonVariants({
                            variant: 'ghost',
                            className: `aria-[current=page]:bg-muted aria-[current=page]:text-foreground ${linkClassName}`,
                        })}
                    >
                        {label}
                    </HostLink>
                </li>
            ))}
        </ul>
    );
}

/**
 * Frames every public page: the skip link, the header with the site menu (a menu button below the
 * desktop width), and the footer.
 */
export function SiteLayout({
    publisher,
    signupsOpen,
    children,
}: {
    publisher: Publisher;
    signupsOpen: boolean;
    children: ReactNode;
}) {
    const t = useMessages();
    const [open, setOpen] = useState(false);
    const { url } = usePage();
    const { site, app } = useHosts();
    const path = url.split(/[?#]/)[0];
    // While the signup is open it is the one primary button, so signing in steps back.
    const signInVariant = signupsOpen ? 'outline' : 'default';
    const menu = [
        { href: `${site}/functies`, label: t.site.nav.features },
        { href: `${site}/prijzen`, label: t.site.nav.pricing },
        { href: `${site}/veiligheid`, label: t.site.nav.security },
        { href: `${site}/over`, label: t.site.nav.about },
        { href: `${site}/contact`, label: t.site.nav.contact },
    ];
    const identity = [
        publisher.name,
        publisher.kvk && `${t.site.footer.kvk} ${publisher.kvk}`,
        publisher.address,
    ].filter((part): part is string => Boolean(part));

    return (
        <div className="flex min-h-svh flex-col bg-background">
            <a
                href="#main"
                className="sr-only focus:not-sr-only focus:fixed focus:top-2 focus:left-2 focus:z-50 focus:rounded-md focus:bg-background focus:p-2"
            >
                {t.layout.skip}
            </a>
            <header className="sticky top-0 z-40 border-b bg-background/85 backdrop-blur">
                <div className="mx-auto flex max-w-6xl items-center justify-between gap-6 px-6 py-3">
                    <HostLink
                        href={`${site}/`}
                        aria-label={t.site.home}
                        className="flex items-center gap-2 rounded-md text-lg font-extrabold tracking-[-0.035em] outline-none focus-visible:ring-3 focus-visible:ring-ring/50"
                    >
                        <img src={mark} alt="" className="size-8" />
                        OpenCash
                    </HostLink>
                    <nav aria-label={t.site.nav.label} className="hidden lg:block">
                        <MenuLinks menu={menu} path={path} className="flex gap-1" />
                    </nav>
                    <div className="hidden items-center gap-2 lg:flex">
                        <LanguageSwitch />
                        <HostLink href={`${app}/sign-in`} className={buttonVariants({ variant: signInVariant })}>
                            {t.site.signIn}
                        </HostLink>
                    </div>
                    <Sheet open={open} onOpenChange={setOpen}>
                        <SheetTrigger
                            render={
                                <Button
                                    variant="outline"
                                    size="icon"
                                    className="lg:hidden"
                                    aria-label={t.site.nav.open}
                                />
                            }
                        >
                            <MenuIcon aria-hidden="true" />
                        </SheetTrigger>
                        <SheetContent side="right" className="gap-0">
                            <SheetHeader>
                                <SheetTitle className="text-lg font-bold">{t.site.nav.title}</SheetTitle>
                            </SheetHeader>
                            <nav aria-label={t.site.nav.label} className="px-4">
                                <MenuLinks
                                    menu={menu}
                                    path={path}
                                    className="flex flex-col gap-1"
                                    linkClassName="w-full justify-start text-base"
                                    onNavigate={() => setOpen(false)}
                                />
                            </nav>
                            <SheetFooter>
                                <LanguageSwitch quiet />
                                <SignUp
                                    open={signupsOpen}
                                    size="default"
                                    className="justify-center"
                                    onNavigate={() => setOpen(false)}
                                />
                                <HostLink
                                    href={`${app}/sign-in`}
                                    className={buttonVariants({ variant: signInVariant })}
                                    onClick={() => setOpen(false)}
                                >
                                    {t.site.signIn}
                                </HostLink>
                            </SheetFooter>
                        </SheetContent>
                    </Sheet>
                </div>
            </header>

            <main id="main" tabIndex={-1} className="flex-1 outline-none">
                {children}
            </main>

            <footer className="border-t bg-secondary text-sm text-muted-foreground">
                <div className="mx-auto flex max-w-6xl flex-col gap-10 px-6 py-14">
                    <div className="grid gap-10 lg:grid-cols-[1.2fr_3fr]">
                        <div className="flex flex-col gap-3">
                            <p className="flex items-center gap-2 text-lg font-extrabold tracking-[-0.035em] text-foreground">
                                <img src={mark} alt="" className="size-7" />
                                OpenCash
                            </p>
                            <p>{t.site.motto}</p>
                        </div>
                        <nav aria-label={t.site.footer.label} className="grid grid-cols-2 gap-8 sm:grid-cols-4">
                            <FooterColumn
                                title={t.site.footer.columns.product}
                                links={[
                                    { href: `${site}/functies`, label: t.site.pages.features },
                                    { href: `${site}/prijzen`, label: t.site.pages.pricing },
                                    { href: `${site}/veiligheid`, label: t.site.pages.security },
                                    { href: `${app}/sign-in`, label: t.site.signIn },
                                ]}
                            />
                            <FooterColumn
                                title={t.site.footer.columns.organisation}
                                links={[
                                    { href: `${site}/over`, label: t.site.pages.about },
                                    { href: `${site}/contact`, label: t.site.pages.contact },
                                    { href: repository, label: t.site.pages.github },
                                ]}
                            />
                            <FooterColumn
                                title={t.site.footer.columns.legal}
                                links={[
                                    { href: `${site}/juridisch/privacyverklaring`, label: t.site.pages.privacy },
                                    {
                                        href: `${site}/juridisch/verwerkersovereenkomst`,
                                        label: t.site.pages.processing,
                                    },
                                    { href: `${site}/juridisch/gebruiksvoorwaarden`, label: t.site.pages.terms },
                                    { href: `${site}/juridisch/export`, label: t.site.pages.export },
                                    { href: `${site}/juridisch/toegankelijkheid`, label: t.site.pages.accessibility },
                                    {
                                        href: `${site}/juridisch/kwetsbaarheid-melden`,
                                        label: t.site.pages.vulnerability,
                                    },
                                ]}
                            />
                            <FooterColumn
                                title={t.site.footer.columns.help}
                                links={[
                                    { href: t.site.pages.manualUrl, label: t.site.pages.manual },
                                    { href: `${repository}/issues/new/choose`, label: t.site.pages.issue },
                                ]}
                            />
                        </nav>
                    </div>
                    <div className="flex flex-col gap-4 border-t pt-6 md:flex-row md:items-center md:justify-between">
                        <div className="flex flex-col gap-1">
                            {(identity.length > 0 || publisher.email) && (
                                <p className="flex flex-wrap gap-x-3 gap-y-1">
                                    {identity.map((part) => (
                                        <span key={part}>{part}</span>
                                    ))}
                                    {publisher.email && (
                                        <a href={`mailto:${publisher.email}`} className={link}>
                                            {publisher.email}
                                        </a>
                                    )}
                                </p>
                            )}
                            <p className="flex flex-wrap gap-x-3 gap-y-1">
                                {publisher.name && <span>© {publisher.name}</span>}
                                <a href={`${repository}/blob/main/LICENSE`} className={link}>
                                    {t.site.footer.licence}
                                </a>
                            </p>
                        </div>
                        <LanguageSwitch quiet />
                    </div>
                </div>
            </footer>
        </div>
    );
}
