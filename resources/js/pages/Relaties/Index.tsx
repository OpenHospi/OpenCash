// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Link, router } from '@inertiajs/react';
import { ContactIcon, PlusIcon, SearchIcon } from 'lucide-react';

import { Page } from '@/components/page';
import { type PageOf, PageLinks } from '@/components/page-links';
import { type RelatieKind, RelatieDialog } from '@/components/relatie-dialog';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Empty, EmptyHeader, EmptyMedia, EmptyTitle } from '@/components/ui/empty';
import { Field, FieldLabel } from '@/components/ui/field';
import { InputGroup, InputGroupAddon, InputGroupInput } from '@/components/ui/input-group';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Switch } from '@/components/ui/switch';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group';
import { useFormat, useMessages } from '@/lang';
import { Form } from '@/lib/form';

/** What a relatie owes the vereniging and what the vereniging owes it, in cents. */
export interface Open {
    receivable: number;
    payable: number;
}

/** A relatie with its open items today. */
interface Listed extends Open {
    id: number;
    name: string;
    kind: RelatieKind;
    inactive: boolean;
}

type Filter = 'alle' | 'openstaand' | 'leden' | 'niet-leden';
type Sort = 'naam' | 'open';

/** What the list searched for, which relaties it shows and how it sorted them. */
interface Query {
    zoek: string | null;
    filter: Filter;
    inactief: boolean;
    sorteer: Sort;
}

interface Props {
    relaties: Listed[];
    /** The open items of the lines without a relatie, on the last page of the whole list. */
    overig: Open | null;
    page: PageOf;
    query: Query;
    canConfigure: boolean;
}

const RELATIES = '/relaties';
const FILTERS: Filter[] = ['alle', 'openstaand', 'leden', 'niet-leden'];
const SORTS: Sort[] = ['naam', 'open'];

/** The query string of the list, without its defaults. */
function search(query: Query, page = 1): string {
    const params = new URLSearchParams({
        ...(query.zoek ? { zoek: query.zoek } : {}),
        ...(query.filter === 'alle' ? {} : { filter: query.filter }),
        ...(query.inactief ? { inactief: 'true' } : {}),
        ...(query.sorteer === 'naam' ? {} : { sorteer: query.sorteer }),
        ...(page > 1 ? { page: String(page) } : {}),
    });
    const text = params.toString();
    return text ? `${RELATIES}?${text}` : RELATIES;
}

/** Lists the members, suppliers and sponsors with what each owes and is owed today (#973). */
export default function Index({ relaties, overig, page, query, canConfigure }: Props) {
    const t = useMessages();
    const r = t.relaties;
    const { money } = useFormat();
    const amount = (cents: number) => (cents === 0 ? '' : money(cents));
    const narrow = (change: Partial<Query>) =>
        router.get(search({ ...query, ...change }), {}, { preserveScroll: true });
    const narrowed = query.zoek !== null || query.filter !== 'alle' || query.inactief;
    const sorts = SORTS.map((value) => ({ value, label: r.sorts[value] }));

    return (
        <Page
            title={t.navigation.relaties}
            action={
                canConfigure && (
                    <RelatieDialog
                        trigger={
                            <Button>
                                <PlusIcon data-icon="inline-start" />
                                {r.add}
                            </Button>
                        }
                    />
                )
            }
            filters={
                <>
                    <Form action={RELATIES} method="get" role="search" className="w-full sm:w-80">
                        {query.filter !== 'alle' && <input type="hidden" name="filter" value={query.filter} />}
                        {query.inactief && <input type="hidden" name="inactief" value="true" />}
                        {query.sorteer !== 'naam' && <input type="hidden" name="sorteer" value={query.sorteer} />}
                        <InputGroup>
                            <InputGroupAddon>
                                <SearchIcon />
                            </InputGroupAddon>
                            <InputGroupInput
                                type="search"
                                name="zoek"
                                defaultValue={query.zoek ?? ''}
                                aria-label={r.searchLabel}
                                placeholder={r.search}
                            />
                        </InputGroup>
                    </Form>
                    <ToggleGroup
                        variant="outline"
                        spacing={0}
                        aria-label={r.show}
                        value={[query.filter]}
                        onValueChange={(value: string[]) => {
                            const next = FILTERS.find((filter) => filter === value[0]);
                            if (next) narrow({ filter: next });
                        }}
                        className="flex-wrap"
                    >
                        {FILTERS.map((filter) => (
                            <ToggleGroupItem key={filter} value={filter}>
                                {r.filters[filter]}
                            </ToggleGroupItem>
                        ))}
                    </ToggleGroup>
                    <Field orientation="horizontal" className="w-auto">
                        <Switch
                            id="inactief"
                            checked={query.inactief}
                            onCheckedChange={(inactief) => narrow({ inactief })}
                        />
                        <FieldLabel htmlFor="inactief">{r.showInactive}</FieldLabel>
                    </Field>
                    <Field className="w-auto">
                        <FieldLabel htmlFor="sorteer" className="sr-only">
                            {r.sort}
                        </FieldLabel>
                        <Select
                            value={query.sorteer}
                            items={sorts}
                            onValueChange={(value: string | null) => {
                                const next = SORTS.find((sort) => sort === value);
                                if (next) narrow({ sorteer: next });
                            }}
                        >
                            <SelectTrigger id="sorteer" className="w-full sm:w-52">
                                <SelectValue />
                            </SelectTrigger>
                            <SelectContent>
                                {sorts.map((sort) => (
                                    <SelectItem key={sort.value} value={sort.value}>
                                        {sort.label}
                                    </SelectItem>
                                ))}
                            </SelectContent>
                        </Select>
                    </Field>
                </>
            }
        >
            {relaties.length === 0 && overig === null ? (
                narrowed ? (
                    <p className="text-muted-foreground">{r.noMatch}</p>
                ) : (
                    <Empty className="border border-dashed">
                        <EmptyHeader>
                            <EmptyMedia variant="icon">
                                <ContactIcon />
                            </EmptyMedia>
                            <EmptyTitle>{r.none}</EmptyTitle>
                        </EmptyHeader>
                    </Empty>
                )
            ) : (
                <div className="flex flex-col gap-4">
                    <div className="overflow-x-auto rounded-lg border">
                        <Table>
                            <TableCaption className="sr-only">{t.navigation.relaties}</TableCaption>
                            <TableHeader className="bg-muted">
                                <TableRow>
                                    <TableHead scope="col">{r.name}</TableHead>
                                    <TableHead scope="col" className="hidden sm:table-cell">
                                        {r.kind}
                                    </TableHead>
                                    <TableHead scope="col" className="text-right">
                                        {r.receivable}
                                    </TableHead>
                                    <TableHead scope="col" className="text-right">
                                        {r.payable}
                                    </TableHead>
                                </TableRow>
                            </TableHeader>
                            <TableBody>
                                {relaties.map((relatie) => (
                                    <TableRow
                                        key={relatie.id}
                                        className="relative cursor-pointer has-focus-visible:bg-muted/50"
                                    >
                                        <TableCell className="whitespace-normal">
                                            <div className="flex flex-wrap items-center gap-2">
                                                <Link
                                                    href={`${RELATIES}/${relatie.id}`}
                                                    className="font-medium underline-offset-4 outline-none after:absolute after:inset-0 hover:underline focus-visible:underline focus-visible:after:ring-2 focus-visible:after:ring-ring focus-visible:after:ring-inset"
                                                >
                                                    {relatie.name}
                                                </Link>
                                                {relatie.inactive && <Badge variant="outline">{r.inactive}</Badge>}
                                            </div>
                                        </TableCell>
                                        <TableCell className="hidden sm:table-cell">{r.kinds[relatie.kind]}</TableCell>
                                        <TableCell className="text-right tabular-nums">
                                            {amount(relatie.receivable)}
                                        </TableCell>
                                        <TableCell className="text-right tabular-nums">
                                            {amount(relatie.payable)}
                                        </TableCell>
                                    </TableRow>
                                ))}
                                {overig && (
                                    <TableRow>
                                        <TableCell className="text-muted-foreground">{r.overig}</TableCell>
                                        <TableCell className="hidden sm:table-cell" />
                                        <TableCell className="text-right tabular-nums">
                                            {amount(overig.receivable)}
                                        </TableCell>
                                        <TableCell className="text-right tabular-nums">
                                            {amount(overig.payable)}
                                        </TableCell>
                                    </TableRow>
                                )}
                            </TableBody>
                        </Table>
                    </div>
                    <div className="flex flex-col items-center gap-2 sm:flex-row sm:justify-between">
                        <p className="text-sm text-muted-foreground">{r.count(page.total)}</p>
                        <PageLinks page={page} href={(number) => search(query, number)} />
                    </div>
                </div>
            )}
        </Page>
    );
}
