// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { Form, Link, router, useForm } from '@inertiajs/react';
import { FileTextIcon, NotebookPenIcon, SearchIcon, UploadIcon } from 'lucide-react';
import { useState } from 'react';

import { AmountInput } from '@/components/AmountInput';
import { FormDialog } from '@/components/form-dialog';
import { Page } from '@/components/page';
import { RowActions } from '@/components/row-actions';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Empty, EmptyHeader, EmptyMedia, EmptyTitle } from '@/components/ui/empty';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { InputGroup, InputGroupAddon, InputGroupInput } from '@/components/ui/input-group';
import { Item, ItemActions, ItemContent, ItemDescription, ItemGroup, ItemMedia, ItemTitle } from '@/components/ui/item';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs';
import { useFormat, useMessages, validationMessage } from '@/lang';

/** A document without an entry. */
interface Unlinked {
    id: number;
    name: string;
    /** The day it was uploaded. */
    date: string;
    pages: number;
}

/** A document in the archive, with the entry it belongs to. */
interface Archived {
    id: number;
    name: string;
    /** The date of its entry, or the day it was uploaded. */
    date: string;
    /** The total of its entry, in cents. */
    cents: number | null;
    kostenplaats: string | null;
    entry: { id: number; number: string } | null;
}

interface Filters {
    status: 'gekoppeld' | 'los' | null;
    kostenplaats: number | null;
    van: string | null;
    tot: string | null;
    bedrag: number | null;
    zoek: string | null;
}

interface Props {
    canBook: boolean;
    boekjaren: { id: number; label: string }[];
    boekjaar: number;
    kostenplaatsen: { value: string; label: string }[];
    filters: Filters;
    inbox: Unlinked[];
    archive: Archived[];
}

const DOCUMENTEN = '/documenten';
const ALL = 'alle';

/** The documents still to link and the archive of every document (docs/ARCHITECTURE.md 4.10). */
export default function Index({ canBook, boekjaren, boekjaar, kostenplaatsen, filters, inbox, archive }: Props) {
    const t = useMessages();
    const d = t.documenten;
    const { date, money } = useFormat();
    const filtered = Object.values(filters).some((value) => value !== null);
    const years = boekjaren.map((item) => ({ value: String(item.id), label: item.label }));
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
                                    <ItemMedia variant="image" className="size-16">
                                        <img
                                            src={`${DOCUMENTEN}/${document.id}/pagina/1`}
                                            alt={d.preview(document.name)}
                                            loading="lazy"
                                            className="bg-white object-cover object-top"
                                        />
                                    </ItemMedia>
                                    <ItemContent className="min-w-48">
                                        <ItemTitle className="break-all">{document.name}</ItemTitle>
                                        <ItemDescription>{d.uploaded(date(document.date))}</ItemDescription>
                                    </ItemContent>
                                    <ItemActions>
                                        <RowActions
                                            name={document.name}
                                            actions={[
                                                ...(canBook
                                                    ? [
                                                          {
                                                              label: t.newBooking.fromDocument,
                                                              icon: NotebookPenIcon,
                                                              href: `/boekingen/nieuw?document=${document.id}`,
                                                          },
                                                      ]
                                                    : []),
                                                {
                                                    label: d.download,
                                                    icon: FileTextIcon,
                                                    onSelect: () =>
                                                        window.location.assign(`${DOCUMENTEN}/${document.id}/bestand`),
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
                        <Field>
                            <FieldLabel htmlFor="boekjaar">{t.common.boekjaar}</FieldLabel>
                            <Select
                                name="boekjaar"
                                items={years}
                                value={String(boekjaar)}
                                onValueChange={(value: string | null) =>
                                    value && router.get(DOCUMENTEN, { boekjaar: value })
                                }
                            >
                                <SelectTrigger id="boekjaar">
                                    <SelectValue />
                                </SelectTrigger>
                                <SelectContent>
                                    {years.map((item) => (
                                        <SelectItem key={item.value} value={item.value}>
                                            {item.label}
                                        </SelectItem>
                                    ))}
                                </SelectContent>
                            </Select>
                        </Field>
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
                                                <a
                                                    href={`${DOCUMENTEN}/${document.id}/bestand`}
                                                    className="underline-offset-4 hover:underline"
                                                >
                                                    {document.name}
                                                </a>
                                            </TableCell>
                                            <TableCell className="tabular-nums">{date(document.date)}</TableCell>
                                            <TableCell className="hidden lg:table-cell">
                                                {document.kostenplaats ?? ''}
                                            </TableCell>
                                            <TableCell className="text-right tabular-nums">
                                                {document.cents === null ? '' : money(document.cents)}
                                            </TableCell>
                                            <TableCell>
                                                {document.entry ? (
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

/** Uploads up to five PDFs or photos at once into the list of documents still to link. */
function Upload() {
    const t = useMessages();
    const d = t.documenten;
    const [open, setOpen] = useState(false);
    const form = useForm<{ files: File[] }>({ files: [] });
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
            onSubmit={() => form.post(DOCUMENTEN, { onSuccess: () => setOpen(false) })}
        >
            <Field data-invalid={error ? true : undefined}>
                <FieldLabel htmlFor="upload">{d.files}</FieldLabel>
                <Input
                    id="upload"
                    type="file"
                    accept="image/jpeg,image/png,image/webp,application/pdf"
                    multiple
                    required
                    aria-invalid={error ? true : undefined}
                    onChange={(event) => form.setData('files', Array.from(event.currentTarget.files ?? []))}
                />
                <FieldError>{error && validationMessage(t, error)}</FieldError>
            </Field>
        </FormDialog>
    );
}
