// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, usePage } from '@inertiajs/react';
import {
    ArrowRightIcon,
    ArrowUpIcon,
    CheckIcon,
    CreditCardIcon,
    HeartIcon,
    LandmarkIcon,
    UsersIcon,
    WalletIcon,
    type LucideIcon,
} from 'lucide-react';

import { IconTile, PageTitle, Ring, SiteLayout, Soon, type Publisher } from '@/components/site';
import { Accordion, AccordionContent, AccordionItem, AccordionTrigger } from '@/components/ui/accordion';
import { Card, CardContent, CardHeader } from '@/components/ui/card';
import {
    Table,
    TableBody,
    TableCaption,
    TableCell,
    TableFooter,
    TableHead,
    TableHeader,
    TableRow,
} from '@/components/ui/table';
import { useFormat, useMessages } from '@/lang';

/**
 * The prices the page names in euro cents, and the day they were read: the providers' list prices
 * without btw, and what OpenCash itself costs with btw, as the server computes it.
 */
interface Prices {
    checked: string;
    hetzner_app: number;
    hetzner_vault: number;
    hetzner_storage: number;
    domain_now: number;
    domain_year: number;
    app: number;
    vault: number;
    storage: number;
    domain_year_incl: number;
    domain_month: number;
    total: number;
    mollie_ideal: number;
    congressus_start: number;
    congressus_plus: number;
    congressus_member: number;
}

type Note = 'hetzner' | 'domain' | 'mollie' | 'ponto' | 'congressus';

const order: Note[] = ['hetzner', 'domain', 'mollie', 'ponto', 'congressus'];

const outbound = 'inline-flex items-center gap-1.5 self-start font-semibold text-primary underline underline-offset-4';

/** A footnote number in the text, linked to its note at the foot of the page. */
function Marker({ note }: { note: Note }) {
    const t = useMessages().site.pricingPage.notes;
    const n = order.indexOf(note) + 1;
    return (
        <sup className="ms-0.5">
            <a
                id={`ref-${note}`}
                href={`#note-${note}`}
                aria-label={t.note(n)}
                className="rounded-sm px-0.5 font-semibold text-primary underline-offset-2 outline-none hover:underline focus-visible:ring-3 focus-visible:ring-ring/50"
            >
                {n}
            </a>
        </sup>
    );
}

/** Tells that OpenCash is free, what it costs to run, and what integrations cost at their provider. */
export default function Pricing({
    publisher,
    signupsOpen,
    prices,
}: {
    publisher: Publisher;
    signupsOpen: boolean;
    prices: Prices;
}) {
    const t = useMessages().site;
    const page = t.pricingPage;
    const own = page.own;
    const { money, date } = useFormat();
    const { locale } = usePage().props;
    const zero = new Intl.NumberFormat(locale, { style: 'currency', currency: 'EUR', maximumFractionDigits: 0 }).format(
        0,
    );
    const running: { label: string; by: string; cents: number; note?: Note }[] = [
        { label: own.app, by: own.hetzner, cents: prices.app, note: 'hetzner' },
        { label: own.vault, by: own.hetzner, cents: prices.vault, note: 'hetzner' },
        { label: own.backups, by: own.hetzner, cents: prices.storage, note: 'hetzner' },
        {
            label: own.domain,
            by: own.perYear(money(prices.domain_year_incl)),
            cents: prices.domain_month,
            note: 'domain',
        },
        { label: own.mail, by: own.google, cents: 0 },
        { label: own.errors, by: own.sentry, cents: 0 },
    ];
    const elsewhere: { id: Note | 'bank'; icon: LucideIcon; text: string[]; href?: string }[] = [
        { id: 'mollie', icon: CreditCardIcon, text: page.elsewhere.mollie, href: 'https://www.mollie.com/nl/pricing' },
        {
            id: 'ponto',
            icon: LandmarkIcon,
            text: page.elsewhere.ponto,
            href: 'https://myponto.com/en/pricing/customer-paying-model/',
        },
        {
            id: 'congressus',
            icon: UsersIcon,
            text: page.elsewhere.congressus,
            href: 'https://www.congressus.nl/tarieven',
        },
        { id: 'bank', icon: WalletIcon, text: page.elsewhere.bank },
    ];
    const notes: Record<Note, { text: string; sources: string[] }> = {
        hetzner: {
            text: page.notes.hetzner(
                money(prices.hetzner_app),
                money(prices.hetzner_vault),
                money(prices.hetzner_storage),
            ),
            sources: [
                'https://www.hetzner.com/cloud/cost-optimized/',
                'https://www.hetzner.com/storage/object-storage/',
            ],
        },
        domain: {
            text: page.notes.domain(
                money(prices.domain_year),
                money(prices.domain_now),
                money(prices.domain_year_incl),
                money(prices.domain_month),
            ),
            sources: [],
        },
        mollie: { text: page.notes.mollie(money(prices.mollie_ideal)), sources: ['https://www.mollie.com/nl/pricing'] },
        ponto: { text: page.notes.ponto, sources: ['https://myponto.com/en/pricing/customer-paying-model/'] },
        congressus: {
            text: page.notes.congressus(
                money(prices.congressus_start),
                money(prices.congressus_plus),
                money(prices.congressus_member),
            ),
            sources: ['https://www.congressus.nl/tarieven'],
        },
    };
    const faq: string[][] = [
        [page.faq.stop.question, page.faq.stop.answer(money(prices.total))],
        page.faq.leave,
        page.faq.donate,
    ];

    return (
        <SiteLayout publisher={publisher} signupsOpen={signupsOpen}>
            <PageTitle title={t.pages.pricing} lead={page.lead} />
            <div className="mx-auto flex max-w-6xl flex-col gap-20 px-6 py-16 lg:py-24">
                <div className="grid gap-6 md:grid-cols-2">
                    <section aria-labelledby="opencash" className="site-reveal flex">
                        <Card className="relative w-full overflow-hidden bg-primary text-primary-foreground ring-0">
                            <Ring
                                stroke="currentColor"
                                bars={false}
                                className="pointer-events-none absolute -right-16 -bottom-20 size-64 opacity-10"
                            />
                            <CardHeader className="relative gap-2">
                                <h2 id="opencash" className="text-2xl font-extrabold tracking-tight">
                                    OpenCash
                                </h2>
                                <p className="flex items-baseline gap-2">
                                    <span className="text-5xl font-extrabold tracking-tight">{zero}</span>
                                    <span className="text-primary-foreground/85">{page.forever}</span>
                                </p>
                            </CardHeader>
                            <CardContent className="relative flex flex-col gap-4">
                                <p className="text-base font-semibold">{page.unlimited}</p>
                                <ul className="flex flex-col gap-3 text-base">
                                    {page.points.map((point) => (
                                        <li key={point} className="flex gap-3">
                                            <CheckIcon className="mt-1 size-4 shrink-0" aria-hidden="true" />
                                            {point}
                                        </li>
                                    ))}
                                </ul>
                                <p className="text-sm text-primary-foreground/85">{page.fileSize}</p>
                            </CardContent>
                        </Card>
                    </section>
                    <section aria-labelledby="funding" className="site-reveal flex">
                        <Card className="relative w-full overflow-hidden bg-brand-accent text-on-brand-accent ring-0">
                            <Ring
                                stroke="currentColor"
                                bars={false}
                                className="pointer-events-none absolute -right-16 -bottom-20 size-64 opacity-10"
                            />
                            <CardHeader className="relative gap-4">
                                <span className="flex size-11 items-center justify-center rounded-lg bg-on-brand-accent/10">
                                    <HeartIcon className="size-5" aria-hidden="true" />
                                </span>
                                <h2 id="funding" className="text-2xl font-extrabold tracking-tight">
                                    {page.funding[0]}
                                </h2>
                            </CardHeader>
                            <CardContent className="relative flex flex-col gap-4 text-base">
                                <p>{page.funding[1]}</p>
                                <p className="flex flex-wrap items-center gap-2 font-semibold">
                                    {t.aboutPage.donate}
                                    <Soon />
                                </p>
                            </CardContent>
                        </Card>
                    </section>
                </div>

                <section aria-labelledby="own" className="site-reveal flex max-w-3xl flex-col gap-6">
                    <h2 id="own" className="text-3xl font-extrabold tracking-tight">
                        {own.title}
                    </h2>
                    <Table className="text-base">
                        <TableCaption className="sr-only">{own.caption}</TableCaption>
                        <TableHeader>
                            <TableRow>
                                <TableHead scope="col">{own.item}</TableHead>
                                <TableHead scope="col" className="text-right">
                                    {own.amount}
                                </TableHead>
                            </TableRow>
                        </TableHeader>
                        <TableBody>
                            {running.map(({ label, by, cents, note }) => (
                                <TableRow key={label}>
                                    <TableHead scope="row" className="h-auto py-2 font-normal whitespace-normal">
                                        <span className="font-medium">{label}</span>
                                        <span className="block text-sm text-muted-foreground">
                                            {by}
                                            {note && <Marker note={note} />}
                                        </span>
                                    </TableHead>
                                    <TableCell className="text-right align-top tabular-nums">{money(cents)}</TableCell>
                                </TableRow>
                            ))}
                        </TableBody>
                        <TableFooter>
                            <TableRow>
                                <TableHead scope="row" className="font-bold whitespace-normal">
                                    {own.total}
                                </TableHead>
                                <TableCell className="text-right font-bold tabular-nums">
                                    {money(prices.total)}
                                </TableCell>
                            </TableRow>
                        </TableFooter>
                    </Table>
                </section>

                <section aria-labelledby="elsewhere" className="flex flex-col gap-6">
                    <div className="flex flex-col gap-2">
                        <h2 id="elsewhere" className="text-3xl font-extrabold tracking-tight">
                            {page.elsewhere.title}
                        </h2>
                        <p className="max-w-2xl text-lg text-muted-foreground">{page.elsewhere.lead}</p>
                    </div>
                    <ul className="grid gap-4 md:grid-cols-2">
                        {elsewhere.map(({ id, icon, text: [title, body, link], href }) => (
                            <li
                                key={id}
                                className="site-reveal flex flex-col gap-4 rounded-xl border bg-card p-6 sm:flex-row"
                            >
                                <IconTile icon={icon} />
                                <div className="flex min-w-0 flex-col gap-2">
                                    <h3 className="text-lg font-bold">{title}</h3>
                                    <p className="text-muted-foreground">
                                        {body}
                                        {id !== 'bank' && <Marker note={id} />}
                                    </p>
                                    {href && link && (
                                        <a href={href} className={outbound}>
                                            {link}
                                            <ArrowRightIcon className="size-4" aria-hidden="true" />
                                        </a>
                                    )}
                                </div>
                            </li>
                        ))}
                    </ul>
                </section>

                <section aria-labelledby="faq" className="flex max-w-3xl flex-col gap-4">
                    <h2 id="faq" className="text-3xl font-extrabold tracking-tight">
                        {page.faq.title}
                    </h2>
                    <Accordion>
                        {faq.map(([question, answer]) => (
                            <AccordionItem key={question} value={question}>
                                <AccordionTrigger className="text-base font-semibold">{question}</AccordionTrigger>
                                <AccordionContent className="text-base text-muted-foreground">
                                    <p>{answer}</p>
                                </AccordionContent>
                            </AccordionItem>
                        ))}
                    </Accordion>
                    <Link href="/juridisch/verwerkersovereenkomst" className={outbound}>
                        {page.faq.read}
                        <ArrowRightIcon className="size-4" aria-hidden="true" />
                    </Link>
                </section>

                <section
                    aria-labelledby="notes"
                    className="flex flex-col gap-4 border-t pt-8 text-sm text-muted-foreground"
                >
                    <h2 id="notes" className="text-base font-bold text-foreground">
                        {page.notes.title}
                    </h2>
                    <ol className="flex flex-col gap-4">
                        {order.map((note, index) => (
                            <li key={note} id={`note-${note}`} className="flex scroll-mt-24 gap-2">
                                <span className="font-semibold text-foreground">{index + 1}.</span>
                                <span className="flex min-w-0 flex-col items-start gap-1">
                                    <span>{notes[note].text}</span>
                                    {notes[note].sources.map((source) => (
                                        <a
                                            key={source}
                                            href={source}
                                            className="break-all underline underline-offset-4"
                                        >
                                            {source}
                                        </a>
                                    ))}
                                    <a
                                        href={`#ref-${note}`}
                                        aria-label={page.notes.back(index + 1)}
                                        className="inline-flex size-6 items-center justify-center rounded-sm text-primary outline-none focus-visible:ring-3 focus-visible:ring-ring/50"
                                    >
                                        <ArrowUpIcon className="size-4" aria-hidden="true" />
                                    </a>
                                </span>
                            </li>
                        ))}
                    </ol>
                    <p>{page.notes.checked(date(prices.checked))}</p>
                </section>
            </div>
        </SiteLayout>
    );
}
