// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router } from '@inertiajs/react';
import { PencilIcon } from 'lucide-react';
import { useRef, useState } from 'react';

import { BoekjaarSelect, type Boekjaren } from '@/components/boekjaar-select';
import { FormDialog } from '@/components/form-dialog';
import { fieldsOf } from '@/components/make-asset-dialog';
import { Page } from '@/components/page';
import { Button } from '@/components/ui/button';
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, FieldDescription, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { Textarea } from '@/components/ui/textarea';
import { useFormat, useMessages, validationMessage } from '@/lang';

type Kind = 'onroerende_zaak' | 'roerende_zaak' | 'investeringsdienst';
type Basis = 'omzet' | 'onroerend';

interface Row {
    id: number;
    name: string;
    kind: Kind;
    year: number;
    term: number;
    /** The proceeds of a levering in this boekjaar, which herziet the rest of the term at once. */
    levering: number | null;
    btw: number;
    share: number | null;
    deducted: number | null;
    allowed: number | null;
    herziening: number | null;
}

/** A deduction ratio the penningmeester set for the boekjaar. */
interface Ratio {
    basis: Basis;
    percentage: number;
    proposed: number | null;
    reason: string | null;
}

/** The omzet of the boekjaar with and without a right to deduction, in cents, as the server summed it. */
interface ProRata {
    taxed: number;
    exempt: number;
    percentage: number | null;
}

interface Props {
    boekjaren: Boekjaren;
    proRata: ProRata;
    ratios: Ratio[];
    canSet: boolean;
    source: string | null;
    rows: Row[];
    errors: Record<string, string>;
}

const REPORT = '/rapporten/herziening';

/** Shows the herziening of the btw on each fixed asset in its term, as the server computed it. */
export default function Herziening({ boekjaren, proRata, ratios, canSet, source, rows, errors }: Props) {
    const t = useMessages();
    const h = t.herziening;
    const { money } = useFormat();
    const amount = (cents: number | null) => (cents === null ? '' : money(cents));

    return (
        <Page
            title={t.navigation.herziening}
            crumbs={[{ label: t.navigation.rapporten }]}
            line={t.rapporten.reportOnly}
            filters={<BoekjaarSelect boekjaren={boekjaren} href={REPORT} />}
        >
            {rows.length === 0 ? (
                <p className="text-sm text-muted-foreground">{h.empty}</p>
            ) : (
                <>
                    <div className="grid gap-4 md:grid-cols-2">
                        {bases(rows).map((basis) => (
                            <RatioCard
                                key={basis}
                                basis={basis}
                                boekjaar={boekjaren.shown}
                                proRata={proRata}
                                ratio={ratios.find((ratio) => ratio.basis === basis)}
                                canSet={canSet}
                                errors={errors}
                            />
                        ))}
                    </div>
                    <div className="overflow-x-auto rounded-lg border">
                        <Table>
                            <TableCaption className="sr-only">{h.caption}</TableCaption>
                            <TableHeader className="bg-muted">
                                <TableRow>
                                    <TableHead scope="col">{t.vasteActiva.asset}</TableHead>
                                    <TableHead scope="col" className="text-right">
                                        {t.vasteActiva.btw}
                                    </TableHead>
                                    <TableHead scope="col" className="hidden text-right sm:table-cell">
                                        {h.share}
                                    </TableHead>
                                    <TableHead scope="col" className="hidden text-right md:table-cell">
                                        {h.deducted}
                                    </TableHead>
                                    <TableHead scope="col" className="hidden text-right md:table-cell">
                                        {h.allowed}
                                    </TableHead>
                                    <TableHead scope="col" className="text-right">
                                        {h.herziening}
                                    </TableHead>
                                </TableRow>
                            </TableHeader>
                            <TableBody>
                                {rows.map((row) => (
                                    <TableRow key={row.id}>
                                        <TableHead scope="row" className="font-normal whitespace-normal">
                                            {row.name}
                                            <div className="text-xs text-muted-foreground">
                                                {t.vasteActiva.kinds[row.kind]} · {h.year(row.year, row.term)}
                                                {row.levering !== null && ` · ${h.levering}`}
                                            </div>
                                        </TableHead>
                                        <TableCell className="text-right tabular-nums">{money(row.btw)}</TableCell>
                                        <TableCell className="hidden text-right tabular-nums sm:table-cell">
                                            {amount(row.share)}
                                        </TableCell>
                                        <TableCell className="hidden text-right tabular-nums md:table-cell">
                                            {amount(row.deducted)}
                                        </TableCell>
                                        <TableCell className="hidden text-right tabular-nums md:table-cell">
                                            {amount(row.allowed)}
                                        </TableCell>
                                        <TableCell className="text-right tabular-nums">
                                            {row.herziening === null ? '' : money(row.herziening)}
                                        </TableCell>
                                    </TableRow>
                                ))}
                            </TableBody>
                        </Table>
                    </div>
                </>
            )}
            {source && (
                <p className="text-xs text-muted-foreground">
                    {h.source}: {source}
                </p>
            )}
        </Page>
    );
}

/** Returns the bases the assets of the rows need, the omzet first. */
function bases(rows: Row[]): Basis[] {
    const needed: Basis[] = [];
    if (rows.some((row) => row.kind !== 'onroerende_zaak')) needed.push('omzet');
    if (rows.some((row) => row.kind === 'onroerende_zaak')) needed.push('onroerend');
    return needed;
}

/** Shows the ratio of one basis with the omzet pro rata the server proposes, and sets it. */
function RatioCard({
    basis,
    boekjaar,
    proRata,
    ratio,
    canSet,
    errors,
}: {
    basis: Basis;
    boekjaar: number;
    proRata: ProRata;
    ratio: Ratio | undefined;
    canSet: boolean;
    errors: Record<string, string>;
}) {
    const t = useMessages();
    const h = t.herziening;
    const { money } = useFormat();
    const fields = useRef<HTMLDivElement>(null);
    const [open, setOpen] = useState(false);
    const error = (field: string) => errors[field] && validationMessage(t, errors[field]);
    const proposed = basis === 'omzet' ? proRata.percentage : null;
    const id = `ratio-${basis}`;

    return (
        <Card>
            <CardHeader>
                <CardTitle>
                    <h2>{h.bases[basis]}</h2>
                </CardTitle>
                <CardDescription>
                    {ratio ? h.set(ratio.percentage) : h.notSet}
                    {proposed !== null && ` · ${h.proposal(proposed)}`}
                </CardDescription>
                {canSet && (
                    <CardAction>
                        <FormDialog
                            trigger={
                                <Button variant="outline" size="sm" aria-label={h.setFor(h.bases[basis])}>
                                    <PencilIcon data-icon="inline-start" />
                                    {h.setButton}
                                </Button>
                            }
                            open={open}
                            onOpenChange={setOpen}
                            title={h.bases[basis]}
                            submit={t.common.save}
                            onSubmit={() => {
                                const data = fieldsOf(fields);
                                router.put(
                                    '/rapporten/herziening/verhouding',
                                    {
                                        boekjaar,
                                        basis,
                                        percentage: data.percentage ?? null,
                                        reason: data.reason || null,
                                    },
                                    { preserveScroll: true, preserveState: true, onSuccess: () => setOpen(false) },
                                );
                            }}
                        >
                            <div ref={fields} className="contents">
                                <Field data-invalid={errors.percentage ? true : undefined}>
                                    <FieldLabel htmlFor={`${id}-percentage`}>{h.percentage}</FieldLabel>
                                    <Input
                                        id={`${id}-percentage`}
                                        name="percentage"
                                        type="number"
                                        min={0}
                                        max={100}
                                        required
                                        inputMode="numeric"
                                        className="max-w-24"
                                        defaultValue={ratio?.percentage ?? proposed ?? undefined}
                                    />
                                    <FieldError>{error('percentage')}</FieldError>
                                </Field>
                                <Field data-invalid={errors.reason ? true : undefined}>
                                    <FieldLabel htmlFor={`${id}-reason`}>{h.reason}</FieldLabel>
                                    <Textarea
                                        id={`${id}-reason`}
                                        name="reason"
                                        maxLength={500}
                                        defaultValue={ratio?.reason ?? undefined}
                                    />
                                    <FieldDescription>
                                        {basis === 'omzet' ? h.reasonOmzet : h.reasonOnroerend}
                                    </FieldDescription>
                                    <FieldError>{error('reason')}</FieldError>
                                </Field>
                            </div>
                        </FormDialog>
                    </CardAction>
                )}
            </CardHeader>
            <CardContent className="grid gap-1 text-sm">
                {basis === 'omzet' && (
                    <dl className="grid grid-cols-[1fr_auto] gap-x-4 gap-y-1">
                        <dt>{h.taxed}</dt>
                        <dd className="text-right tabular-nums">{money(proRata.taxed)}</dd>
                        <dt>{h.exempt}</dt>
                        <dd className="text-right tabular-nums">{money(proRata.exempt)}</dd>
                    </dl>
                )}
                {ratio?.reason && <p className="text-muted-foreground">{ratio.reason}</p>}
            </CardContent>
        </Card>
    );
}
