// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { Head, Link } from '@inertiajs/react';
import { CheckIcon, ShieldIcon, XIcon, ZapIcon } from 'lucide-react';

import mark from '../../../../../assets/brand/opencash-mark.svg';
import { FormDialog } from '@/components/form-dialog';
import { type RowDialog, RowActions, rowActionsCell } from '@/components/row-actions';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Field, FieldLabel } from '@/components/ui/field';
import { RadioGroup, RadioGroupItem } from '@/components/ui/radio-group';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { Textarea } from '@/components/ui/textarea';
import { useFormat, useMessages } from '@/lang';
import type { Messages } from '@/lang/nl';

type Reason = keyof Messages['admin']['reasons'];

interface Application {
    id: string;
    name: string;
    city: string;
    kvk: keyof Messages['admin']['kvk'];
    login: string;
    domain: string;
    role: string;
    secondBoard: boolean;
    dpa: string;
    submitted: string;
    fast: boolean;
    about?: string;
    link?: string;
    applicant?: string;
}
interface Appeal {
    id: string;
    name: string;
    reason: Reason;
    decided: string;
    by: string;
    note: string;
}

/** The OpenCash team's own frame: the review queue with metadata only and the appeals; it never shows a vereniging's books. */
export default function Admin({
    tab,
    queue,
    appeals,
}: {
    tab: 'aanmeldingen' | 'bezwaren';
    queue: Application[];
    appeals: Appeal[];
}) {
    const t = useMessages();
    const a = t.admin;
    const { date, dateTime } = useFormat();
    const tabs = [
        { key: 'aanmeldingen', label: a.queue, href: '/_fixtures/admin' },
        { key: 'bezwaren', label: a.appeals, href: '/_fixtures/admin?state=bezwaren' },
    ];

    return (
        <>
            <Head title={a.title} />
            <a
                href="#main"
                className="sr-only focus:not-sr-only focus:fixed focus:top-2 focus:left-2 focus:z-50 focus:rounded-md focus:bg-background focus:p-2"
            >
                {t.layout.skip}
            </a>
            <header className="flex min-h-14 flex-wrap items-center gap-3 border-b px-4 py-2">
                <img src={mark} alt="" className="size-7" />
                <span className="font-semibold">{a.title}</span>
                <Badge variant="outline" className="ml-auto h-auto whitespace-normal">
                    <ShieldIcon />
                    {a.metadataOnly}
                </Badge>
            </header>
            <nav aria-label={a.title} className="flex gap-1 border-b px-4">
                {tabs.map((item) => (
                    <Link
                        key={item.key}
                        href={item.href}
                        aria-current={tab === item.key ? 'page' : undefined}
                        className="-mb-px border-b-2 border-transparent px-3 py-3 text-sm font-medium text-muted-foreground aria-[current=page]:border-primary aria-[current=page]:text-foreground"
                    >
                        {item.label}
                    </Link>
                ))}
            </nav>
            <main id="main" tabIndex={-1} className="flex flex-col gap-6 p-4 md:p-6">
                <h1 className="text-2xl font-semibold tracking-tight">{tab === 'bezwaren' ? a.appeals : a.queue}</h1>
                {tab === 'aanmeldingen' ? (
                    <div className="overflow-x-auto rounded-lg border">
                        <Table>
                            <TableCaption className="sr-only">{a.caption}</TableCaption>
                            <TableHeader className="bg-muted">
                                <TableRow>
                                    <TableHead scope="col">{t.common.name}</TableHead>
                                    <TableHead scope="col">{a.kvkResult}</TableHead>
                                    <TableHead scope="col" className="hidden md:table-cell">
                                        {a.login}
                                    </TableHead>
                                    <TableHead scope="col" className="hidden lg:table-cell">
                                        {a.dpa}
                                    </TableHead>
                                    <TableHead scope="col" className="hidden sm:table-cell">
                                        {a.submitted}
                                    </TableHead>
                                    <TableHead scope="col">
                                        <span className="sr-only">{t.common.actions}</span>
                                    </TableHead>
                                </TableRow>
                            </TableHeader>
                            <TableBody>
                                {queue.map((application) => (
                                    <TableRow key={application.id} className="align-top">
                                        <TableHead scope="row" className="font-normal whitespace-normal">
                                            <div className="flex flex-wrap items-center gap-2 font-medium">
                                                {application.name}
                                                {application.fast && (
                                                    <Badge variant="secondary">
                                                        <ZapIcon />
                                                        {a.fast}
                                                    </Badge>
                                                )}
                                            </div>
                                            <div className="text-muted-foreground">
                                                {application.city} · {application.role} · {application.domain}
                                            </div>
                                            {application.about && (
                                                <div className="text-muted-foreground">{application.about}</div>
                                            )}
                                            {application.link && (
                                                <div className="text-muted-foreground break-all">
                                                    {application.link}
                                                </div>
                                            )}
                                            {application.applicant && (
                                                <div className="text-muted-foreground">
                                                    {a.applicant}: {application.applicant}
                                                </div>
                                            )}
                                        </TableHead>
                                        <TableCell className="whitespace-normal">{a.kvk[application.kvk]}</TableCell>
                                        <TableCell className="hidden whitespace-normal md:table-cell">
                                            {application.login}
                                            <div className="text-muted-foreground">
                                                {a.secondBoard}: {application.secondBoard ? a.yes : a.no}
                                            </div>
                                        </TableCell>
                                        <TableCell className="hidden whitespace-normal lg:table-cell">
                                            {application.dpa}
                                        </TableCell>
                                        <TableCell className="hidden tabular-nums sm:table-cell">
                                            {dateTime(application.submitted)}
                                        </TableCell>
                                        <TableCell className={rowActionsCell}>
                                            <RowActions
                                                name={application.name}
                                                actions={[
                                                    { label: a.approve, icon: CheckIcon, onSelect: () => undefined },
                                                    {
                                                        label: a.reject,
                                                        icon: XIcon,
                                                        destructive: true,
                                                        dialog: (dialog) => (
                                                            <Reject name={application.name} dialog={dialog} />
                                                        ),
                                                    },
                                                ]}
                                            />
                                        </TableCell>
                                    </TableRow>
                                ))}
                            </TableBody>
                        </Table>
                    </div>
                ) : (
                    <>
                        <Alert>
                            <ShieldIcon />
                            <AlertDescription>{a.appealDecideBy}</AlertDescription>
                        </Alert>
                        <div className="overflow-x-auto rounded-lg border">
                            <Table>
                                <TableCaption className="sr-only">{a.appealCaption}</TableCaption>
                                <TableHeader className="bg-muted">
                                    <TableRow>
                                        <TableHead scope="col">{t.common.name}</TableHead>
                                        <TableHead scope="col">{a.reason}</TableHead>
                                        <TableHead scope="col" className="hidden md:table-cell">
                                            {a.decision}
                                        </TableHead>
                                        <TableHead scope="col">
                                            <span className="sr-only">{t.common.actions}</span>
                                        </TableHead>
                                    </TableRow>
                                </TableHeader>
                                <TableBody>
                                    {appeals.map((appeal) => (
                                        <TableRow key={appeal.id} className="align-top">
                                            <TableHead scope="row" className="font-normal whitespace-normal">
                                                <div className="font-medium">{appeal.name}</div>
                                                <div className="text-muted-foreground">{appeal.note}</div>
                                            </TableHead>
                                            <TableCell className="whitespace-normal">
                                                {a.reasons[appeal.reason]}
                                            </TableCell>
                                            <TableCell className="hidden md:table-cell">
                                                {date(appeal.decided)} · {appeal.by}
                                            </TableCell>
                                            <TableCell className={rowActionsCell}>
                                                <RowActions
                                                    name={appeal.name}
                                                    actions={[
                                                        { label: a.grant, icon: CheckIcon, onSelect: () => undefined },
                                                        { label: a.uphold, icon: XIcon, onSelect: () => undefined },
                                                    ]}
                                                />
                                            </TableCell>
                                        </TableRow>
                                    ))}
                                </TableBody>
                            </Table>
                        </div>
                    </>
                )}
            </main>
        </>
    );
}

/** Rejects an application with one of the fixed reasons and an optional note for the applicant. */
function Reject({ name, dialog }: { name: string; dialog: RowDialog }) {
    const a = useMessages().admin;
    const reasons = Object.keys(a.reasons) as Reason[];

    return (
        <FormDialog {...dialog} title={`${a.reject}: ${name}`} submit={a.decide}>
            <Field>
                <FieldLabel id="reason-label">{a.reason}</FieldLabel>
                <RadioGroup aria-labelledby="reason-label" defaultValue={reasons[0]}>
                    {reasons.map((reason) => (
                        <Field key={reason} orientation="horizontal">
                            <RadioGroupItem id={`reason-${reason}`} value={reason} />
                            <FieldLabel htmlFor={`reason-${reason}`} className="font-normal">
                                {a.reasons[reason]}
                            </FieldLabel>
                        </Field>
                    ))}
                </RadioGroup>
            </Field>
            <Field>
                <FieldLabel htmlFor="reject-note">{a.note}</FieldLabel>
                <Textarea id="reject-note" />
            </Field>
        </FormDialog>
    );
}
