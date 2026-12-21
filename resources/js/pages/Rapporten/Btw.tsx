// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, router } from '@inertiajs/react';
import { CircleCheckIcon, CircleDashedIcon } from 'lucide-react';
import { useRef, useState } from 'react';

import { DatePicker } from '@/components/DatePicker';
import { FormDialog } from '@/components/form-dialog';
import { Hint } from '@/components/hint';
import { Badge } from '@/components/ui/badge';
import { Button, buttonVariants } from '@/components/ui/button';

import { ExportMenu } from '@/components/export-menu';
import { Page } from '@/components/page';
import { Card, CardAction, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, FieldLabel } from '@/components/ui/field';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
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
import { useFormat, useMessages, validationMessage } from '@/lang';
import type { Messages } from '@/lang/nl';

type Rubriek = keyof Messages['rapporten']['rubrieken'];

interface Tijdvak {
    from: string;
    to: string;
}

/**
 * One rubriek of the aangifte, exact and in the whole euros the aangifte takes; null where the form
 * has no field, `href` where lines lie behind it.
 */
interface BtwRow {
    rubriek: Rubriek;
    base: number | null;
    btw: number | null;
    aangifteBase: number | null;
    aangifteBtw: number | null;
    href: string | null;
}

/** The mark that a tijdvak is aangegeven; `on` is null for one filed elsewhere on an unknown date. */
interface Mark {
    id: number;
    on: string | null;
    elsewhere: boolean;
}

interface Props {
    tijdvak: Tijdvak;
    tijdvakken: Tijdvak[];
    sections: { section: `${keyof Messages['rapporten']['sections']}`; rows: BtwRow[] }[];
    total: number;
    aangifteTotal: number;
    btwId: string | null;
    /** The tijdvak's aangegeven mark; null for a tijdvak the vereniging was not btw-plichtig in. */
    aangifte: { from: string; mark: Mark | null } | null;
    /** Only the penningmeester marks a tijdvak. */
    canMark: boolean;
    errors: Partial<Record<'tijdvak' | 'aangegeven_on', string>>;
    drill: {
        rubriek: Rubriek;
        back: string;
        lines: {
            id: number | null;
            date: string;
            number: string;
            description: string;
            account: string;
            base: number;
            btw: number;
        }[];
    } | null;
}

/** The omzet and the btw of one tijdvak per rubriek of the aangifte, laid out like the form; a figure opens its lines. */
export default function Btw({
    tijdvak,
    tijdvakken,
    sections,
    total,
    aangifteTotal,
    btwId,
    aangifte,
    canMark,
    errors,
    drill,
}: Props) {
    const t = useMessages();
    const r = t.rapporten;
    const { money, whole, date } = useFormat();
    const label = (period: Tijdvak) => `${date(period.from)} – ${date(period.to)}`;
    const shown = label(tijdvak);
    // A field the form does not have stays blank. The exact amount shows under the aangifte's whole
    // euros where the rounding changed it.
    const amount = (rounded: number, exact: number) => (
        <>
            {whole(rounded)}
            {rounded !== exact && (
                <span className="block text-xs text-muted-foreground">
                    <span className="sr-only">{r.exact} </span>
                    {money(exact)}
                </span>
            )}
        </>
    );
    const figure = (row: BtwRow, rounded: number | null, exact: number | null) =>
        rounded === null || exact === null ? null : exact !== 0 && row.href ? (
            <Link href={row.href} className="underline-offset-4 hover:underline">
                {amount(rounded, exact)}
                <span className="sr-only">, {r.openRubriek(row.rubriek)}</span>
            </Link>
        ) : (
            amount(rounded, exact)
        );
    const items = tijdvakken.map((period) => ({ value: period.from, label: label(period) }));

    return (
        <Page
            title={t.navigation.btw}
            crumbs={[{ label: t.navigation.rapporten }]}
            line={btwId ? `${t.btw.btwIdShown(btwId)} · ${r.reportOnly}` : r.reportOnly}
            action={
                <>
                    {aangifte && canMark && (
                        <Marking from={aangifte.from} label={shown} mark={aangifte.mark} errors={errors} />
                    )}
                    <ExportMenu href={`/rapporten/btw?tijdvak=${tijdvak.from}`} />
                </>
            }
            filters={
                <Field orientation="horizontal" className="w-auto">
                    <FieldLabel htmlFor="tijdvak" className="flex-none">
                        {r.tijdvak}
                    </FieldLabel>
                    <Select
                        items={items}
                        value={tijdvak.from}
                        onValueChange={(value: string | null) =>
                            value && router.get('/rapporten/btw', { tijdvak: value }, { preserveScroll: true })
                        }
                    >
                        <SelectTrigger id="tijdvak" className="w-auto min-w-48">
                            <SelectValue />
                        </SelectTrigger>
                        <SelectContent>
                            {items.map((item) => (
                                <SelectItem key={item.value} value={item.value}>
                                    {item.label}
                                </SelectItem>
                            ))}
                        </SelectContent>
                    </Select>
                </Field>
            }
        >
            {aangifte && <MarkStatus mark={aangifte.mark} />}
            {errors.tijdvak && <p className="text-sm text-destructive">{validationMessage(t, errors.tijdvak)}</p>}
            <div className="flex flex-col gap-6">
                <Card>
                    <CardContent>
                        <Table stickyColumn>
                            <TableCaption className="sr-only">{r.caption(t.navigation.btw, shown)}</TableCaption>
                            <TableHeader>
                                <TableRow>
                                    <TableHead scope="col" className="hidden w-12 sm:table-cell">
                                        {r.rubriek}
                                    </TableHead>
                                    <TableHead scope="col">
                                        <span className="sm:hidden">{r.rubriek}</span>
                                        <span className="sr-only max-sm:hidden">{t.common.description}</span>
                                    </TableHead>
                                    <TableHead scope="col" className="text-right">
                                        {r.base}
                                    </TableHead>
                                    <TableHead scope="col" className="text-right">
                                        <span className="inline-flex items-center gap-1">
                                            <Hint text={r.aangifteHint} />
                                            {r.btw}
                                        </span>
                                    </TableHead>
                                </TableRow>
                            </TableHeader>
                            {sections.map(({ section, rows }) => (
                                <TableBody key={section}>
                                    <TableRow className="bg-muted/50 hover:bg-muted/50">
                                        <TableHead
                                            scope="colgroup"
                                            colSpan={4}
                                            className="font-medium whitespace-normal"
                                        >
                                            <span className="tabular-nums">{section}</span> {r.sections[section]}
                                        </TableHead>
                                    </TableRow>
                                    {rows.map((row) => (
                                        <TableRow key={row.rubriek}>
                                            <TableCell className="hidden text-muted-foreground tabular-nums sm:table-cell">
                                                {row.rubriek}
                                            </TableCell>
                                            <TableHead
                                                scope="row"
                                                className="font-normal whitespace-normal hyphens-auto max-sm:wrap-anywhere"
                                            >
                                                <span className="text-muted-foreground tabular-nums sm:hidden">
                                                    {row.rubriek}{' '}
                                                </span>
                                                {r.rubrieken[row.rubriek]}
                                            </TableHead>
                                            <TableCell className="text-right tabular-nums">
                                                {figure(row, row.aangifteBase, row.base)}
                                            </TableCell>
                                            <TableCell className="text-right tabular-nums">
                                                {figure(row, row.aangifteBtw, row.btw)}
                                            </TableCell>
                                        </TableRow>
                                    ))}
                                </TableBody>
                            ))}
                            <TableFooter>
                                <TableRow>
                                    <TableCell className="hidden sm:table-cell" />
                                    <TableHead scope="row" className="whitespace-normal">
                                        {r.totalBtw}
                                    </TableHead>
                                    <TableCell />
                                    <TableCell className="text-right font-medium tabular-nums">
                                        {amount(aangifteTotal, total)}
                                    </TableCell>
                                </TableRow>
                            </TableFooter>
                        </Table>
                    </CardContent>
                </Card>
                {drill && (
                    <Card>
                        <CardHeader>
                            <CardTitle>
                                <h2>{r.rubriekLines(drill.rubriek)}</h2>
                            </CardTitle>
                            <CardAction>
                                <Link href={drill.back} className={buttonVariants({ variant: 'outline', size: 'sm' })}>
                                    {r.allRubrieken}
                                </Link>
                            </CardAction>
                        </CardHeader>
                        <CardContent>
                            <Table stickyColumn>
                                <TableCaption className="sr-only">{r.rubriekLines(drill.rubriek)}</TableCaption>
                                <TableHeader>
                                    <TableRow>
                                        <TableHead scope="col">{t.common.date}</TableHead>
                                        <TableHead scope="col">{t.common.description}</TableHead>
                                        <TableHead scope="col">{r.account}</TableHead>
                                        <TableHead scope="col" className="text-right">
                                            {r.base}
                                        </TableHead>
                                        <TableHead scope="col" className="text-right">
                                            {r.btw}
                                        </TableHead>
                                    </TableRow>
                                </TableHeader>
                                <TableBody>
                                    {drill.lines.map((line, index) => (
                                        <TableRow key={`${line.id}-${index}`}>
                                            <TableCell className="tabular-nums">{date(line.date)}</TableCell>
                                            <TableHead
                                                scope="row"
                                                className="font-normal whitespace-normal hyphens-auto max-sm:wrap-anywhere"
                                            >
                                                {line.description}
                                                <span className="block text-xs text-muted-foreground tabular-nums">
                                                    {line.id === null ? (
                                                        line.number
                                                    ) : (
                                                        <Link
                                                            href={`/boekingen/${line.id}`}
                                                            className="underline-offset-4 hover:underline"
                                                        >
                                                            {line.number}
                                                        </Link>
                                                    )}
                                                </span>
                                            </TableHead>
                                            <TableCell className="whitespace-normal">{line.account}</TableCell>
                                            <TableCell className="text-right tabular-nums">
                                                {money(line.base)}
                                            </TableCell>
                                            <TableCell className="text-right tabular-nums">{money(line.btw)}</TableCell>
                                        </TableRow>
                                    ))}
                                </TableBody>
                            </Table>
                        </CardContent>
                    </Card>
                )}
            </div>
        </Page>
    );
}

const AANGIFTEN = '/rapporten/btw/aangiften';

/** Whether the tijdvak is aangegeven, and when. */
function MarkStatus({ mark }: { mark: Mark | null }) {
    const t = useMessages();
    const { date } = useFormat();
    const text =
        mark === null
            ? t.btw.notAangegeven
            : mark.on === null
              ? t.btw.elsewhereUnknown
              : mark.elsewhere
                ? t.btw.elsewhere(date(mark.on))
                : t.btw.aangegevenOnDate(date(mark.on));

    return (
        <div className="flex items-center gap-1">
            <Badge variant={mark ? 'secondary' : 'outline'}>
                {mark ? <CircleCheckIcon /> : <CircleDashedIcon />}
                {text}
            </Badge>
            <Hint text={t.btw.aangiftenWhy} />
        </div>
    );
}

/** Marks the tijdvak as aangegeven on a date the penningmeester picks, or takes the mark away. */
function Marking({
    from,
    label,
    mark,
    errors,
}: {
    /** The first day of the aangifte tijdvak. */
    from: string;
    label: string;
    mark: Mark | null;
    errors: Props['errors'];
}) {
    const t = useMessages();
    const fields = useRef<HTMLDivElement>(null);
    const [open, setOpen] = useState(false);

    if (mark) {
        return (
            <Button
                variant="outline"
                aria-label={t.btw.unmarkFor(label)}
                onClick={() => router.delete(`${AANGIFTEN}/${mark.id}`, { preserveScroll: true })}
            >
                {t.btw.unmark}
            </Button>
        );
    }

    return (
        <FormDialog
            open={open}
            onOpenChange={setOpen}
            trigger={<Button>{t.btw.markShort}</Button>}
            title={t.btw.markFor(label)}
            submit={t.btw.mark}
            onSubmit={() => {
                const on = fields.current?.querySelector<HTMLInputElement>('input[name="aangegeven_on"]')?.value;
                router.post(
                    AANGIFTEN,
                    { tijdvak: from, aangegeven_on: on ?? '' },
                    { preserveScroll: true, onSuccess: () => setOpen(false) },
                );
            }}
        >
            <div ref={fields}>
                <DatePicker
                    name="aangegeven_on"
                    label={t.btw.aangegevenOn}
                    error={errors.aangegeven_on && validationMessage(t, errors.aangegeven_on)}
                />
            </div>
        </FormDialog>
    );
}
