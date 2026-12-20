// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { type InertiaFormProps, Link } from '@inertiajs/react';
import {
    FileCodeIcon,
    FileIcon,
    FileImageIcon,
    FileTextIcon,
    LinkIcon,
    NotebookPenIcon,
    PencilIcon,
    SearchIcon,
    UploadIcon,
} from 'lucide-react';
import { useState } from 'react';

import { AmountInput } from '@/components/AmountInput';
import { type BankChoices, type BankLine, BankLineDialog, useBankLineLabel } from '@/components/bank-line-dialog';
import { FormDialog } from '@/components/form-dialog';
import { useBoekjaar } from '@/components/boekjaar-menu';
import { DocumentPreview } from '@/components/document-preview';
import { Page } from '@/components/page';
import { RowActions, type RowDialog } from '@/components/row-actions';
import { Badge } from '@/components/ui/badge';
import { Checkbox } from '@/components/ui/checkbox';
import { Button } from '@/components/ui/button';
import { Empty, EmptyHeader, EmptyMedia, EmptyTitle } from '@/components/ui/empty';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { InputGroup, InputGroupAddon, InputGroupInput } from '@/components/ui/input-group';
import { Item, ItemActions, ItemContent, ItemDescription, ItemGroup, ItemMedia, ItemTitle } from '@/components/ui/item';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Sheet, SheetContent, SheetHeader, SheetTitle, SheetTrigger } from '@/components/ui/sheet';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs';
import { useFormat, useMessages, validationMessage } from '@/lang';
import { Form, useForm } from '@/lib/form';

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

interface Filters {
    status: 'gekoppeld' | 'los' | null;
    kostenplaats: number | null;
    van: string | null;
    tot: string | null;
    bedrag: number | null;
    zoek: string | null;
    tegenpartij: string | null;
}

interface Props {
    canBook: boolean;
    kostenplaatsen: { value: string; label: string }[];
    filters: Filters;
    inbox: Unlinked[];
    archive: Archived[];
    /** The waiting bank lines and what they book against, for the penningmeester only. */
    bank: (BankChoices & { lines: BankLine[] }) | null;
}

const DOCUMENTEN = '/documenten';
const ALL = 'alle';

/** The documents still to link and the archive of every document (docs/ARCHITECTURE.md 4.10). */
export default function Index({ canBook, kostenplaatsen, filters, inbox, archive, bank }: Props) {
    const t = useMessages();
    const d = t.documenten;
    const { date, money } = useFormat();
    const label = useBankLineLabel();
    const proposed = (document: Unlinked) => bank?.lines.find((line) => line.id === document.proposal);
    const filtered = Object.values(filters).some((value) => value !== null);
    const boekjaar = useBoekjaar().id;
    const statuses = [
        { value: ALL, label: d.all },
        { value: 'gekoppeld', label: d.linked },
        { value: 'los', label: d.unlinked },
    ];
    const places = [{ value: ALL, label: d.all }, ...kostenplaatsen];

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
                <TabsContent value="archive" className="flex flex-col gap-4 pt-2">
                    <Form
                        action={DOCUMENTEN}
                        method="get"
                        role="search"
                        className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4"
                        transform={(data) =>
                            Object.fromEntries(
                                Object.entries(data).filter(([, value]) => value !== '' && value !== ALL),
                            )
                        }
                    >
                        <input type="hidden" name="boekjaar" value={boekjaar} />
                        <Field>
                            <FieldLabel htmlFor="status">{d.status}</FieldLabel>
                            <Select name="status" items={statuses} defaultValue={filters.status ?? ALL}>
                                <SelectTrigger id="status">
                                    <SelectValue />
                                </SelectTrigger>
                                <SelectContent>
                                    {statuses.map((item) => (
                                        <SelectItem key={item.value} value={item.value}>
                                            {item.label}
                                        </SelectItem>
                                    ))}
                                </SelectContent>
                            </Select>
                        </Field>
                        <Field>
                            <FieldLabel htmlFor="kostenplaats">{t.common.kostenplaats}</FieldLabel>
                            <Select
                                name="kostenplaats"
                                items={places}
                                defaultValue={filters.kostenplaats === null ? ALL : String(filters.kostenplaats)}
                            >
                                <SelectTrigger id="kostenplaats">
                                    <SelectValue />
                                </SelectTrigger>
                                <SelectContent>
                                    {places.map((item) => (
                                        <SelectItem key={item.value} value={item.value}>
                                            {item.label}
                                        </SelectItem>
                                    ))}
                                </SelectContent>
                            </Select>
                        </Field>
                        <AmountInput name="bedrag" label={d.amount} defaultCents={filters.bedrag ?? undefined} />
                        <Field>
                            <FieldLabel htmlFor="van">{d.from}</FieldLabel>
                            <Input id="van" name="van" type="date" defaultValue={filters.van ?? ''} />
                        </Field>
                        <Field>
                            <FieldLabel htmlFor="tot">{d.to}</FieldLabel>
                            <Input id="tot" name="tot" type="date" defaultValue={filters.tot ?? ''} />
                        </Field>
                        <Field>
                            <FieldLabel htmlFor="tegenpartij">{d.counterparty}</FieldLabel>
                            <Input id="tegenpartij" name="tegenpartij" defaultValue={filters.tegenpartij ?? ''} />
                        </Field>
                        <Field>
                            <FieldLabel htmlFor="zoek">{t.common.search}</FieldLabel>
                            <InputGroup>
                                <InputGroupAddon>
                                    <SearchIcon />
                                </InputGroupAddon>
                                <InputGroupInput
                                    id="zoek"
                                    type="search"
                                    name="zoek"
                                    defaultValue={filters.zoek ?? ''}
                                />
                            </InputGroup>
                        </Field>
                        <Button type="submit" variant="outline" className="self-end">
                            {d.filter}
                        </Button>
                    </Form>
                    {archive.length === 0 ? (
                        <p className="text-muted-foreground">{d.archiveEmpty}</p>
                    ) : (
                        <div className="overflow-x-auto rounded-lg border">
                            <Table>
                                <TableCaption className="sr-only">{d.caption}</TableCaption>
                                <TableHeader className="bg-muted">
                                    <TableRow>
                                        <TableHead scope="col">{d.name}</TableHead>
                                        <TableHead scope="col">{t.common.date}</TableHead>
                                        <TableHead scope="col" className="hidden lg:table-cell">
                                            {t.common.kostenplaats}
                                        </TableHead>
                                        <TableHead scope="col" className="text-right">
                                            {t.common.amount}
                                        </TableHead>
                                        <TableHead scope="col">{d.linked}</TableHead>
                                    </TableRow>
                                </TableHeader>
                                <TableBody>
                                    {archive.map((document) => (
                                        <TableRow key={document.id}>
                                            <TableCell className="max-w-48 truncate">
                                                <a href={document.file} className="underline-offset-4 hover:underline">
                                                    {document.name}
                                                </a>
                                                {document.counterparty && (
                                                    <div className="truncate text-muted-foreground">
                                                        {document.counterparty}
                                                    </div>
                                                )}
                                            </TableCell>
                                            <TableCell className="tabular-nums">
                                                {date(document.date)}
                                                {document.kept && (
                                                    <div className="text-xs text-muted-foreground">
                                                        {document.kept.until === null
                                                            ? d.keptRunning[document.kept.by]
                                                            : d.keptUntil(
                                                                  date(document.kept.until),
                                                                  d.keptBy[document.kept.by],
                                                              )}
                                                    </div>
                                                )}
                                                {canBook && <CurrentDialog document={document} />}
                                            </TableCell>
                                            <TableCell className="hidden lg:table-cell">
                                                {document.kostenplaats ?? ''}
                                            </TableCell>
                                            <TableCell className="text-right tabular-nums">
                                                {document.cents === null ? '' : money(document.cents)}
                                            </TableCell>
                                            <TableCell>
                                                {document.entry?.id === null ? (
                                                    <span className="tabular-nums">{document.entry.number}</span>
                                                ) : document.entry ? (
                                                    <Link
                                                        href={`/boekingen/${document.entry.id}`}
                                                        className="underline-offset-4 tabular-nums hover:underline"
                                                    >
                                                        {document.entry.number}
                                                    </Link>
                                                ) : (
                                                    <span className="text-muted-foreground">{d.unlinked}</span>
                                                )}
                                            </TableCell>
                                        </TableRow>
                                    ))}
                                </TableBody>
                            </Table>
                        </div>
                    )}
                </TabsContent>
            </Tabs>
        </Page>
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
function CurrentDialog({ document }: { document: Archived }) {
    const t = useMessages();
    const d = t.documenten;
    const [open, setOpen] = useState(false);
    const form = useForm<{ until: string; open: boolean }>({
        until: document.current.until ?? '',
        open: document.current.open,
    });
    const id = `current-${document.id}`;

    return (
        <FormDialog
            open={open}
            onOpenChange={(next) => {
                setOpen(next);
                if (!next) form.reset();
            }}
            trigger={
                <Button variant="link" size="sm" className="h-auto p-0 text-xs">
                    {d.current}
                </Button>
            }
            title={d.currentTitle(document.name)}
            submit={t.common.save}
            onSubmit={() => {
                form.transform((data) => ({ until: data.open ? null : data.until || null, open: data.open }));
                form.put(`${DOCUMENTEN}/${document.id}/actueel`, {
                    preserveScroll: true,
                    onSuccess: () => setOpen(false),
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
