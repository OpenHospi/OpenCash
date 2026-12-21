// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { type InertiaFormProps, Link, router } from '@inertiajs/react';
import {
    CalendarClockIcon,
    FileCodeIcon,
    FileIcon,
    FileImageIcon,
    FileTextIcon,
    LinkIcon,
    NotebookPenIcon,
    PencilIcon,
    UploadIcon,
} from 'lucide-react';
import { useState } from 'react';

import { AmountInput } from '@/components/AmountInput';
import { type BankChoices, type BankLine, BankLineDialog, useBankLineLabel } from '@/components/bank-line-dialog';
import { FormDialog } from '@/components/form-dialog';
import { useBoekjaar } from '@/components/boekjaar-menu';
import { DataTableColumnHeader } from '@/components/data-table/column-header';
import { DataTable, type DataTableColumn } from '@/components/data-table/data-table';
import { DataTablePopoverFilter } from '@/components/data-table/popover-filter';
import { type FacetFilter, type TableState, tableHref } from '@/components/data-table/state';
import { DocumentPreview } from '@/components/document-preview';
import { Page } from '@/components/page';
import { Hint } from '@/components/hint';
import { RowActions, type RowDialog, rowActionsCell } from '@/components/row-actions';
import { Badge } from '@/components/ui/badge';
import { Checkbox } from '@/components/ui/checkbox';
import { Button } from '@/components/ui/button';
import { Empty, EmptyHeader, EmptyMedia, EmptyTitle } from '@/components/ui/empty';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Item, ItemActions, ItemContent, ItemDescription, ItemGroup, ItemMedia, ItemTitle } from '@/components/ui/item';
import { Sheet, SheetContent, SheetHeader, SheetTitle, SheetTrigger } from '@/components/ui/sheet';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs';
import { useFormat, useMessages, validationMessage } from '@/lang';
import { useForm } from '@/lib/form';

/** A document without an entry. */
interface Unlinked {
    id: number;
    name: string;
    /** The day it was uploaded. */
    date: string;
    /** The address of each page OpenCash draws of it, empty for an e-invoice without a PDF, and of its file. */
    pages: string[];
    file: string;
    /** What the uploader typed: the amount in cents, the date and the counterparty. */
    cents: number | null;
    datedOn: string | null;
    counterparty: string | null;
    /** The waiting bank line OpenCash proposes, by id. */
    proposal: number | null;
}

/** A document in the archive, with the entry it belongs to. */
interface Archived {
    id: number;
    name: string;
    /** The address that downloads its file. */
    file: string;
    /** The date of its entry, or the day it was uploaded. */
    date: string;
    /** The total of its entry, in cents. */
    cents: number | null;
    counterparty: string | null;
    kostenplaats: string | null;
    /** Its entry; `id` is null for an entry its deleted boekjaar kept for a current document. */
    entry: { id: number | null; number: string } | null;
    /** Until when it is kept and what sets it; `until` is null while an asset or the document runs. */
    kept: { until: string | null; by: 'boekjaar' | 'activum' | 'actueel' } | null;
    /** Until when the penningmeester marked it current ("Actueel tot"), or that it still runs. */
    current: { until: string | null; open: boolean };
}

/** The archive's own filters beside the facets: a date range and the amount of the entry. */
interface Range {
    van: string | null;
    tot: string | null;
    /** In cents. */
    bedrag: number | null;
}

interface Props {
    canBook: boolean;
    kostenplaatsen: { value: string; label: string }[];
    range: Range;
    inbox: Unlinked[];
    archive: Archived[];
    table: TableState;
    /** The waiting bank lines and what they book against, for the penningmeester only. */
    bank: (BankChoices & { lines: BankLine[] }) | null;
}

const DOCUMENTEN = '/documenten';
const SORT = { sort: 'datum', dir: 'desc' } as const;

/** The documents still to link and the archive of every document (docs/ARCHITECTURE.md 4.10). */
export default function Index({ canBook, kostenplaatsen, range, inbox, archive, table, bank }: Props) {
    const t = useMessages();
    const d = t.documenten;
    const { date, money } = useFormat();
    const label = useBankLineLabel();
    const proposed = (document: Unlinked) => bank?.lines.find((line) => line.id === document.proposal);
    const filtered =
        Object.values(range).some((value) => value !== null) ||
        table.query.zoek !== null ||
        Object.values(table.facets).some((facet) => facet.picked.length > 0) ||
        table.page.current > 1;

    return (
        <Page title={t.navigation.documenten} action={canBook && <Upload />}>
            <Tabs defaultValue={filtered ? 'archive' : 'inbox'}>
                <TabsList>
                    <TabsTrigger value="inbox">
                        {d.inbox}
                        <Badge variant="secondary" className="tabular-nums">
                            {inbox.length}
                        </Badge>
                    </TabsTrigger>
                    <TabsTrigger value="archive">{d.archive}</TabsTrigger>
                </TabsList>
                <TabsContent value="inbox" className="pt-2">
                    {inbox.length === 0 ? (
                        <Empty className="border border-dashed">
                            <EmptyHeader>
                                <EmptyMedia variant="icon">
                                    <FileTextIcon />
                                </EmptyMedia>
                                <EmptyTitle>{d.inboxEmpty}</EmptyTitle>
                            </EmptyHeader>
                        </Empty>
                    ) : (
                        <ItemGroup className="gap-3">
                            {inbox.map((document) => (
                                <Item key={document.id} variant="outline" className="flex-wrap">
                                    <ItemMedia variant="icon">
                                        <FileKindIcon name={document.name} />
                                    </ItemMedia>
                                    <ItemContent className="min-w-48">
                                        <ItemTitle className="break-all">
                                            <Sheet>
                                                <SheetTrigger className="text-left underline-offset-4 hover:underline">
                                                    {document.name}
                                                </SheetTrigger>
                                                <SheetContent className="overflow-y-auto data-[side=right]:sm:max-w-xl">
                                                    <SheetHeader>
                                                        <SheetTitle className="pr-8 break-all">
                                                            {document.name}
                                                        </SheetTitle>
                                                    </SheetHeader>
                                                    <div className="px-4 pb-4">
                                                        <DocumentPreview document={document} />
                                                    </div>
                                                </SheetContent>
                                            </Sheet>
                                        </ItemTitle>
                                        <ItemDescription>
                                            {[
                                                document.counterparty,
                                                document.datedOn && date(document.datedOn),
                                                document.cents !== null && money(document.cents),
                                            ]
                                                .filter(Boolean)
                                                .join(' · ') || d.uploaded(date(document.date))}
                                        </ItemDescription>
                                        {proposed(document) && (
                                            <ItemDescription>
                                                {d.suggestion}: {label(proposed(document) as BankLine)}
                                            </ItemDescription>
                                        )}
                                    </ItemContent>
                                    <ItemActions>
                                        <RowActions
                                            name={document.name}
                                            actions={[
                                                ...(bank && bank.lines.length > 0
                                                    ? [
                                                          {
                                                              label: d.linkLine,
                                                              icon: LinkIcon,
                                                              dialog: (dialog: RowDialog) => (
                                                                  <BankLineDialog
                                                                      title={d.linkTitle(document.name)}
                                                                      submit={d.link}
                                                                      line={proposed(document) ?? bank.lines[0]}
                                                                      document={document.id}
                                                                      {...bank}
                                                                      {...dialog}
                                                                  />
                                                              ),
                                                          },
                                                      ]
                                                    : []),
                                                ...(canBook
                                                    ? [
                                                          {
                                                              label: t.newBooking.fromDocument,
                                                              icon: NotebookPenIcon,
                                                              href: `/boekingen/nieuw?document=${document.id}`,
                                                          },
                                                          {
                                                              label: d.describe,
                                                              icon: PencilIcon,
                                                              dialog: (dialog: RowDialog) => (
                                                                  <Describe document={document} {...dialog} />
                                                              ),
                                                          },
                                                      ]
                                                    : []),
                                                {
                                                    label: d.download,
                                                    icon: FileTextIcon,
                                                    onSelect: () => window.location.assign(document.file),
                                                },
                                            ]}
                                        />
                                    </ItemActions>
                                </Item>
                            ))}
                        </ItemGroup>
                    )}
                </TabsContent>
                <TabsContent value="archive" className="pt-2">
                    <Archive
                        canBook={canBook}
                        kostenplaatsen={kostenplaatsen}
                        rows={archive}
                        table={table}
                        range={range}
                    />
                </TabsContent>
            </Tabs>
        </Page>
    );
}

/** The archive of every document of the boekjaar as a data table (#1300). */
function Archive({
    canBook,
    kostenplaatsen,
    rows,
    table,
    range,
}: {
    canBook: boolean;
    kostenplaatsen: { value: string; label: string }[];
    rows: Archived[];
    table: TableState;
    range: Range;
}) {
    const t = useMessages();
    const d = t.documenten;
    const { date, money } = useFormat();
    const boekjaar = useBoekjaar().id;
    const [van, setVan] = useState(range.van ?? '');
    const [tot, setTot] = useState(range.tot ?? '');
    const [bedrag, setBedrag] = useState<number | null>(range.bedrag);
    const filters: FacetFilter[] = [
        {
            name: 'status',
            title: d.status,
            options: [
                { value: 'gekoppeld', label: d.linked },
                { value: 'los', label: d.unlinked },
            ],
        },
        {
            name: 'kostenplaats',
            title: t.common.kostenplaats,
            // The server's value for a document without a kostenplaats is 0.
            options: [...kostenplaatsen, { value: '0', label: t.boekingen.withoutKostenplaats }],
        },
    ];
    const at = (next: Range) => {
        const params = new URLSearchParams({ boekjaar: String(boekjaar) });
        if (next.van) params.set('van', next.van);
        if (next.tot) params.set('tot', next.tot);
        if (next.bedrag !== null) params.set('bedrag', String(next.bedrag));
        return `${DOCUMENTEN}?${params}`;
    };
    const go = (next: Range) =>
        router.get(tableHref(at(next), table, filters, SORT, {}), {}, { preserveScroll: true, replace: true });
    const dates =
        range.van || range.tot
            ? [range.van && date(range.van), range.tot && date(range.tot)].map((day) => day || '…').join(' – ')
            : null;
    const columns: DataTableColumn<Archived>[] = [
        {
            id: 'naam',
            accessorKey: 'name',
            header: ({ column }) => <DataTableColumnHeader column={column} title={d.name} />,
            cell: ({ row }) => (
                <div className="max-w-24 truncate sm:max-w-56">
                    <a href={row.original.file} className="underline-offset-4 hover:underline">
                        {row.original.name}
                    </a>
                    {row.original.counterparty && (
                        <div className="truncate text-muted-foreground">{row.original.counterparty}</div>
                    )}
                    {row.original.entry && (
                        <div className="text-muted-foreground tabular-nums sm:hidden">{row.original.entry.number}</div>
                    )}
                </div>
            ),
        },
        {
            id: 'datum',
            accessorKey: 'date',
            header: ({ column }) => <DataTableColumnHeader column={column} title={t.common.date} />,
            cell: ({ row }) => date(row.original.date),
            meta: { className: 'whitespace-nowrap tabular-nums' },
        },
        {
            id: 'kostenplaats',
            accessorKey: 'kostenplaats',
            header: ({ column }) => <DataTableColumnHeader column={column} title={t.common.kostenplaats} />,
            cell: ({ row }) => row.original.kostenplaats ?? '',
            meta: { className: 'hidden lg:table-cell' },
        },
        {
            id: 'bewaren',
            header: () => (
                <span className="flex items-center gap-1">
                    {d.keptColumn}
                    <Hint text={d.keptRule} />
                </span>
            ),
            enableSorting: false,
            cell: ({ row }) => {
                const kept = row.original.kept;
                if (!kept) return '';
                return (
                    <span className="flex items-center gap-1">
                        {kept.until === null ? d.keptOpen : date(kept.until)}
                        {kept.until === null ? (
                            <Hint text={d.keptRunning[kept.by]} />
                        ) : (
                            kept.by !== 'boekjaar' && <Hint text={d.keptBy[kept.by]} />
                        )}
                    </span>
                );
            },
            meta: { className: 'hidden tabular-nums lg:table-cell' },
        },
        {
            id: 'bedrag',
            accessorKey: 'cents',
            header: ({ column }) => (
                <DataTableColumnHeader column={column} title={t.common.amount} className="justify-end" />
            ),
            cell: ({ row }) => (row.original.cents === null ? '' : money(row.original.cents)),
            meta: { className: 'text-right tabular-nums' },
        },
        {
            id: 'boeking',
            header: d.linked,
            enableSorting: false,
            meta: { className: 'hidden sm:table-cell' },
            cell: ({ row }) => {
                const entry = row.original.entry;
                return entry?.id === null ? (
                    <span className="tabular-nums">{entry.number}</span>
                ) : entry ? (
                    <Link href={`/boekingen/${entry.id}`} className="underline-offset-4 tabular-nums hover:underline">
                        {entry.number}
                    </Link>
                ) : (
                    <span className="text-muted-foreground">{d.unlinked}</span>
                );
            },
        },
        ...(canBook
            ? [
                  {
                      id: 'acties',
                      header: () => <span className="sr-only">{t.common.actions}</span>,
                      enableSorting: false,
                      cell: ({ row }: { row: { original: Archived } }) => (
                          <RowActions
                              name={row.original.name}
                              actions={[
                                  {
                                      label: d.setCurrent,
                                      icon: CalendarClockIcon,
                                      dialog: (dialog: RowDialog) => (
                                          <CurrentDialog document={row.original} {...dialog} />
                                      ),
                                  },
                              ]}
                          />
                      ),
                      meta: { className: rowActionsCell },
                  } satisfies DataTableColumn<Archived>,
              ]
            : []),
    ];

    return (
        <DataTable
            href={at(range)}
            resetHref={at({ van: null, tot: null, bedrag: null })}
            state={table}
            data={rows}
            columns={columns}
            defaultSort={SORT}
            filters={filters}
            search={{ placeholder: d.search, label: d.search }}
            caption={d.caption}
            count={d.count}
            controlsActive={Object.values(range).some((value) => value !== null)}
            controls={
                <>
                    <DataTablePopoverFilter
                        title={t.common.date}
                        value={dates}
                        onApply={() => go({ ...range, van: van || null, tot: tot || null })}
                        onClear={() => go({ ...range, van: null, tot: null })}
                    >
                        <Field>
                            <FieldLabel htmlFor="van">{d.from}</FieldLabel>
                            <Input id="van" type="date" value={van} onChange={(event) => setVan(event.target.value)} />
                        </Field>
                        <Field>
                            <FieldLabel htmlFor="tot">{d.to}</FieldLabel>
                            <Input id="tot" type="date" value={tot} onChange={(event) => setTot(event.target.value)} />
                        </Field>
                    </DataTablePopoverFilter>
                    <DataTablePopoverFilter
                        title={d.amount}
                        value={range.bedrag === null ? null : money(range.bedrag)}
                        onApply={() => go({ ...range, bedrag })}
                        onClear={() => go({ ...range, bedrag: null })}
                    >
                        <AmountInput label={d.amount} defaultCents={range.bedrag ?? undefined} onCents={setBedrag} />
                    </DataTablePopoverFilter>
                </>
            }
        />
    );
}

/** The icon of a file's type, by the extension of the name it was uploaded with. */
function FileKindIcon({ name }: { name: string }) {
    const extension = name.split('.').pop()?.toLowerCase();
    if (extension === 'pdf') {
        return <FileTextIcon />;
    }
    if (extension === 'xml') {
        return <FileCodeIcon />;
    }
    if (['jpg', 'jpeg', 'png', 'webp', 'heic', 'heif'].includes(extension ?? '')) {
        return <FileImageIcon />;
    }
    return <FileIcon />;
}

/** Sets until when a document is current, or that it still runs, which keeps it past its boekjaar. */
function CurrentDialog({ document, ...dialog }: RowDialog & { document: Archived }) {
    const t = useMessages();
    const d = t.documenten;
    const form = useForm<{ until: string; open: boolean }>({
        until: document.current.until ?? '',
        open: document.current.open,
    });
    const id = `current-${document.id}`;

    return (
        <FormDialog
            {...dialog}
            onOpenChange={(next) => {
                dialog.onOpenChange(next);
                if (!next) form.reset();
            }}
            title={d.currentTitle(document.name)}
            submit={t.common.save}
            onSubmit={() => {
                form.transform((data) => ({ until: data.open ? null : data.until || null, open: data.open }));
                form.put(`${DOCUMENTEN}/${document.id}/actueel`, {
                    preserveScroll: true,
                    onSuccess: () => dialog.onOpenChange(false),
                });
            }}
        >
            <Field orientation="horizontal">
                <Checkbox
                    id={`${id}-open`}
                    checked={form.data.open}
                    onCheckedChange={(checked) => form.setData('open', checked === true)}
                />
                <FieldLabel htmlFor={`${id}-open`}>{d.currentOpen}</FieldLabel>
            </Field>
            <Field data-invalid={form.errors.until ? true : undefined}>
                <FieldLabel htmlFor={`${id}-until`}>{d.currentUntil}</FieldLabel>
                <Input
                    id={`${id}-until`}
                    type="date"
                    value={form.data.until}
                    disabled={form.data.open}
                    aria-invalid={form.errors.until ? true : undefined}
                    onChange={(event) => form.setData('until', event.currentTarget.value)}
                />
                <FieldError>{form.errors.until && validationMessage(t, form.errors.until)}</FieldError>
            </Field>
        </FormDialog>
    );
}

/** Uploads up to five PDFs or photos at once into the list of documents still to link. */
function Upload() {
    const t = useMessages();
    const d = t.documenten;
    const [open, setOpen] = useState(false);
    const form = useForm<{ files: File[]; cents: number | null; date: string; counterparty: string }>({
        files: [],
        cents: null,
        date: '',
        counterparty: '',
    });
    const error = Object.entries(form.errors).find(([field]) => field.startsWith('files'))?.[1];

    return (
        <FormDialog
            open={open}
            onOpenChange={(next) => {
                setOpen(next);
                if (!next) form.reset();
            }}
            trigger={
                <Button>
                    <UploadIcon data-icon="inline-start" />
                    {d.upload}
                </Button>
            }
            title={d.upload}
            submit={d.upload}
            onSubmit={() => {
                form.transform((data) => ({
                    ...data,
                    date: data.date || null,
                    counterparty: data.counterparty || null,
                }));
                form.post(DOCUMENTEN, { onSuccess: () => setOpen(false) });
            }}
        >
            <Field data-invalid={error ? true : undefined}>
                <FieldLabel htmlFor="upload">{d.files}</FieldLabel>
                <Input
                    id="upload"
                    type="file"
                    accept="image/jpeg,image/png,image/webp,image/heic,image/heif,application/pdf,.xml,application/xml,text/xml"
                    multiple
                    required
                    aria-invalid={error ? true : undefined}
                    onChange={(event) => form.setData('files', Array.from(event.currentTarget.files ?? []))}
                />
                <FieldError>{error && validationMessage(t, error)}</FieldError>
            </Field>
            <TypedFields form={form} />
        </FormDialog>
    );
}

interface TypedData {
    cents: number | null;
    date: string;
    counterparty: string;
}

/** The amount, date and counterparty the uploader types, so OpenCash can propose a bank line. */
function TypedFields<T extends TypedData>({ form }: { form: InertiaFormProps<T> }) {
    const t = useMessages();
    const d = t.documenten;
    const errors: Partial<Record<string, string>> = form.errors;
    const error = (field: keyof TypedData) => errors[field] && validationMessage(t, errors[field]);
    const set = <K extends keyof TypedData>(field: K, value: TypedData[K]) =>
        form.setData((data) => ({ ...data, [field]: value }));

    return (
        <>
            <AmountInput
                label={d.amount}
                required={false}
                error={error('cents')}
                defaultCents={form.data.cents ?? undefined}
                onCents={(cents) => set('cents', cents)}
            />
            <Field data-invalid={error('date') ? true : undefined}>
                <FieldLabel htmlFor="typed-date">{d.date}</FieldLabel>
                <Input
                    id="typed-date"
                    type="date"
                    value={form.data.date}
                    onChange={(event) => set('date', event.currentTarget.value)}
                />
                <FieldError>{error('date')}</FieldError>
            </Field>
            <Field data-invalid={error('counterparty') ? true : undefined}>
                <FieldLabel htmlFor="typed-counterparty">{d.counterparty}</FieldLabel>
                <Input
                    id="typed-counterparty"
                    value={form.data.counterparty}
                    maxLength={200}
                    onChange={(event) => set('counterparty', event.currentTarget.value)}
                />
                <FieldError>{error('counterparty')}</FieldError>
            </Field>
        </>
    );
}

/** Changes what the uploader typed of a document still to link. */
function Describe({ document, ...dialog }: RowDialog & { document: Unlinked }) {
    const d = useMessages().documenten;
    const form = useForm<TypedData>({
        cents: document.cents,
        date: document.datedOn ?? '',
        counterparty: document.counterparty ?? '',
    });

    return (
        <FormDialog
            {...dialog}
            title={d.typed}
            line={d.typedLine}
            submit={d.describe}
            onSubmit={() => {
                form.transform((data) => ({
                    ...data,
                    date: data.date || null,
                    counterparty: data.counterparty || null,
                }));
                form.put(`${DOCUMENTEN}/${document.id}/gegevens`, {
                    preserveScroll: true,
                    onSuccess: () => dialog.onOpenChange(false),
                });
            }}
        >
            <TypedFields form={form} />
        </FormDialog>
    );
}
