// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { Link } from '@inertiajs/react';
import { FileTextIcon, ImageIcon, LinkIcon, NotebookPenIcon, SearchIcon, UploadIcon } from 'lucide-react';

import { BoekjaarSelect } from '@/components/boekjaar-select';
import { FormDialog } from '@/components/form-dialog';
import { Page } from '@/components/page';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Field, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { InputGroup, InputGroupAddon, InputGroupInput } from '@/components/ui/input-group';
import { Item, ItemActions, ItemContent, ItemDescription, ItemGroup, ItemMedia, ItemTitle } from '@/components/ui/item';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs';
import { useFormat, useMessages } from '@/lang';

interface Unlinked {
    id: string;
    name: string;
    date: string;
    cents: number;
    counterparty: string;
    suggestion: { date: string; description: string; cents: number } | null;
}
interface Archived {
    id: string;
    name: string;
    date: string;
    cents: number | null;
    counterparty: string;
    commissie: string | null;
    entry: string;
}

/** Shows the documents without an entry, each with a suggested bank line, and the archive of every document. */
export default function Documenten({
    canBook,
    boekjaren,
    inbox,
    archive,
}: {
    canBook: boolean;
    boekjaren: string[];
    inbox: Unlinked[];
    archive: Archived[];
}) {
    const t = useMessages();
    const d = t.documenten;
    const { date, money } = useFormat();
    const icon = (name: string) => (name.endsWith('.jpg') || name.endsWith('.png') ? <ImageIcon /> : <FileTextIcon />);

    return (
        <Page
            title={t.navigation.documenten}
            action={
                canBook && (
                    <FormDialog
                        trigger={
                            <Button>
                                <UploadIcon data-icon="inline-start" />
                                {d.upload}
                            </Button>
                        }
                        title={d.upload}
                        submit={d.upload}
                    >
                        <Field>
                            <FieldLabel htmlFor="upload">{t.common.file}</FieldLabel>
                            <Input
                                id="upload"
                                type="file"
                                accept="image/*,application/pdf"
                                capture="environment"
                                multiple
                            />
                        </Field>
                    </FormDialog>
                )
            }
        >
            <Tabs defaultValue="inbox">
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
                    <ItemGroup className="gap-3">
                        {inbox.map((document) => (
                            <Item key={document.id} variant="outline" className="flex-wrap">
                                <ItemMedia variant="icon">{icon(document.name)}</ItemMedia>
                                <ItemContent className="min-w-48">
                                    <ItemTitle className="break-all">{document.name}</ItemTitle>
                                    <ItemDescription>
                                        {document.counterparty} · {date(document.date)} ·{' '}
                                        <span className="tabular-nums">{money(document.cents)}</span>
                                    </ItemDescription>
                                    {document.suggestion && (
                                        <ItemDescription>
                                            {d.suggestion}: {date(document.suggestion.date)}{' '}
                                            {document.suggestion.description}{' '}
                                            <span className="tabular-nums">{money(document.suggestion.cents)}</span>
                                        </ItemDescription>
                                    )}
                                </ItemContent>
                                {canBook && (
                                    <ItemActions className="flex-wrap">
                                        {document.suggestion && (
                                            <Button variant="outline" size="sm">
                                                <LinkIcon data-icon="inline-start" />
                                                {d.link}
                                            </Button>
                                        )}
                                        <Button
                                            size="sm"
                                            nativeButton={false}
                                            render={
                                                <Link
                                                    href={`/_fixtures/boekingen/nieuw?soort=uit&document=${document.id}`}
                                                />
                                            }
                                        >
                                            <NotebookPenIcon data-icon="inline-start" />
                                            {t.newBooking.fromDocument}
                                        </Button>
                                    </ItemActions>
                                )}
                            </Item>
                        ))}
                    </ItemGroup>
                </TabsContent>
                <TabsContent value="archive" className="flex flex-col gap-4 pt-2">
                    <form
                        role="search"
                        className="flex flex-col gap-2 sm:flex-row"
                        onSubmit={(event) => event.preventDefault()}
                    >
                        <BoekjaarSelect boekjaren={boekjaren} />
                        <InputGroup className="sm:w-72">
                            <InputGroupAddon>
                                <SearchIcon />
                            </InputGroupAddon>
                            <InputGroupInput type="search" aria-label={t.common.search} placeholder={d.filter} />
                        </InputGroup>
                    </form>
                    <div className="overflow-x-auto rounded-lg border">
                        <Table>
                            <TableCaption className="sr-only">{d.caption}</TableCaption>
                            <TableHeader className="bg-muted">
                                <TableRow>
                                    <TableHead scope="col">{d.name}</TableHead>
                                    <TableHead scope="col">{t.common.date}</TableHead>
                                    <TableHead scope="col" className="hidden md:table-cell">
                                        {d.counterparty}
                                    </TableHead>
                                    <TableHead scope="col" className="hidden lg:table-cell">
                                        {t.common.commissie}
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
                                        <TableCell className="max-w-48 truncate">{document.name}</TableCell>
                                        <TableCell className="tabular-nums">{date(document.date)}</TableCell>
                                        <TableCell className="hidden md:table-cell">{document.counterparty}</TableCell>
                                        <TableCell className="hidden lg:table-cell">
                                            {document.commissie ?? ''}
                                        </TableCell>
                                        <TableCell className="text-right tabular-nums">
                                            {document.cents === null ? '' : money(document.cents)}
                                        </TableCell>
                                        <TableCell>
                                            <Link
                                                data-stretched="row"
                                                href={`/_fixtures/boekingen/${document.entry}`}
                                                className="underline-offset-4 hover:underline tabular-nums"
                                            >
                                                {document.entry}
                                            </Link>
                                        </TableCell>
                                    </TableRow>
                                ))}
                            </TableBody>
                        </Table>
                    </div>
                </TabsContent>
            </Tabs>
        </Page>
    );
}
