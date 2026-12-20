// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import {
    BoldIcon,
    ChevronDownIcon,
    FileTextIcon,
    InboxIcon,
    ItalicIcon,
    MailIcon,
    PlusIcon,
    SearchIcon,
    SettingsIcon,
    UnderlineIcon,
} from 'lucide-react';
import { type ReactNode, useState } from 'react';
import { Bar, BarChart, CartesianGrid, XAxis } from 'recharts';

import { Accordion, AccordionContent, AccordionItem, AccordionTrigger } from '@/components/ui/accordion';
import {
    AlertDialog,
    AlertDialogAction,
    AlertDialogCancel,
    AlertDialogContent,
    AlertDialogDescription,
    AlertDialogFooter,
    AlertDialogHeader,
    AlertDialogTitle,
    AlertDialogTrigger,
} from '@/components/ui/alert-dialog';
import { AspectRatio } from '@/components/ui/aspect-ratio';
import {
    Attachment,
    AttachmentContent,
    AttachmentDescription,
    AttachmentMedia,
    AttachmentTitle,
} from '@/components/ui/attachment';
import { Avatar, AvatarFallback } from '@/components/ui/avatar';
import { Badge } from '@/components/ui/badge';
import { Bubble, BubbleContent } from '@/components/ui/bubble';
import { Button } from '@/components/ui/button';
import { ButtonGroup, ButtonGroupSeparator, ButtonGroupText } from '@/components/ui/button-group';
import {
    Card,
    CardAction,
    CardContent,
    CardDescription,
    CardFooter,
    CardHeader,
    CardTitle,
} from '@/components/ui/card';
import { Carousel, CarouselContent, CarouselItem, CarouselNext, CarouselPrevious } from '@/components/ui/carousel';
import { type ChartConfig, ChartContainer, ChartTooltip, ChartTooltipContent } from '@/components/ui/chart';
import { Checkbox } from '@/components/ui/checkbox';
import {
    CodeBlock,
    CodeBlockContent,
    CodeBlockCopyButton,
    CodeBlockHeader,
    CodeBlockTitle,
} from '@/components/ui/code-block';
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from '@/components/ui/collapsible';
import {
    Command,
    CommandDialog,
    CommandEmpty,
    CommandGroup,
    CommandInput,
    CommandItem,
    CommandList,
} from '@/components/ui/command';
import { ContextMenu, ContextMenuContent, ContextMenuItem, ContextMenuTrigger } from '@/components/ui/context-menu';
import {
    Dialog,
    DialogClose,
    DialogContent,
    DialogDescription,
    DialogFooter,
    DialogHeader,
    DialogTitle,
    DialogTrigger,
} from '@/components/ui/dialog';
import {
    Drawer,
    DrawerClose,
    DrawerContent,
    DrawerDescription,
    DrawerFooter,
    DrawerHeader,
    DrawerTitle,
    DrawerTrigger,
} from '@/components/ui/drawer';
import {
    DropdownMenu,
    DropdownMenuCheckboxItem,
    DropdownMenuContent,
    DropdownMenuItem,
    DropdownMenuLabel,
    DropdownMenuSeparator,
    DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { Empty, EmptyContent, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle } from '@/components/ui/empty';
import {
    Field,
    FieldDescription,
    FieldError,
    FieldGroup,
    FieldLabel,
    FieldLegend,
    FieldSet,
} from '@/components/ui/field';
import { HoverCard, HoverCardContent, HoverCardTrigger } from '@/components/ui/hover-card';
import { Input } from '@/components/ui/input';
import { InputGroup, InputGroupAddon, InputGroupButton, InputGroupInput } from '@/components/ui/input-group';
import { InputOTP, InputOTPGroup, InputOTPSeparator, InputOTPSlot } from '@/components/ui/input-otp';
import { Item, ItemActions, ItemContent, ItemDescription, ItemMedia, ItemTitle } from '@/components/ui/item';
import { Kbd, KbdGroup } from '@/components/ui/kbd';
import { Marker, MarkerContent } from '@/components/ui/marker';
import {
    Menubar,
    MenubarContent,
    MenubarItem,
    MenubarMenu,
    MenubarSeparator,
    MenubarTrigger,
} from '@/components/ui/menubar';
import { Message, MessageContent, MessageGroup } from '@/components/ui/message';
import {
    NavigationMenu,
    NavigationMenuContent,
    NavigationMenuItem,
    NavigationMenuLink,
    NavigationMenuList,
    NavigationMenuTrigger,
} from '@/components/ui/navigation-menu';
import {
    Pagination,
    PaginationContent,
    PaginationEllipsis,
    PaginationItem,
    PaginationLink,
    PaginationNext,
    PaginationPrevious,
} from '@/components/ui/pagination';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { Progress } from '@/components/ui/progress';
import { RadioGroup, RadioGroupItem } from '@/components/ui/radio-group';
import { ResizableHandle, ResizablePanel, ResizablePanelGroup } from '@/components/ui/resizable';
import { ScrollArea } from '@/components/ui/scroll-area';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Separator } from '@/components/ui/separator';
import { Sheet, SheetContent, SheetDescription, SheetHeader, SheetTitle, SheetTrigger } from '@/components/ui/sheet';
import { Skeleton } from '@/components/ui/skeleton';
import { Slider } from '@/components/ui/slider';
import { Spinner } from '@/components/ui/spinner';
import { Switch } from '@/components/ui/switch';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs';
import { Textarea } from '@/components/ui/textarea';
import { Toaster, toast } from '@/components/ui/toast';
import { Toggle } from '@/components/ui/toggle';
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip';
import { Trace, TraceLine, TraceTitle } from '@/components/ui/trace';

// The gallery of every shadcn/ui component in the base-vega style, grouped as the shadcn docs group
// them. The text is synthetic test data in Dutch, as the rest of this fixture page.

const chartConfig = {
    begroot: { label: 'Begroot', color: 'var(--chart-1)' },
    werkelijk: { label: 'Werkelijk', color: 'var(--chart-2)' },
} satisfies ChartConfig;

const chartData = [
    { maand: 'sep', begroot: 400, werkelijk: 320 },
    { maand: 'okt', begroot: 400, werkelijk: 450 },
    { maand: 'nov', begroot: 300, werkelijk: 280 },
];

function Section({ id, title, children }: { id: string; title: string; children: ReactNode }) {
    return (
        <section aria-labelledby={id} className="flex flex-col gap-4">
            <h2 id={id} className="text-xl font-semibold tracking-tight">
                {title}
            </h2>
            <div className="grid gap-4 lg:grid-cols-2">{children}</div>
        </section>
    );
}

function Demo({ title, children }: { title: string; children: ReactNode }) {
    return (
        <Card>
            <CardHeader>
                <CardTitle className="text-base">{title}</CardTitle>
            </CardHeader>
            <CardContent className="flex-row flex-wrap items-center gap-3">{children}</CardContent>
        </Card>
    );
}

/** Renders every shadcn/ui component in its variants, sizes and states. */
export function Gallery() {
    const [commandOpen, setCommandOpen] = useState(false);

    return (
        <Toaster>
            <div className="flex flex-col gap-10">
                <Section id="g-acties" title="Knoppen en acties">
                    <Demo title="Button">
                        <Button>Standaard</Button>
                        <Button variant="secondary">Secundair</Button>
                        <Button variant="outline">Omlijnd</Button>
                        <Button variant="ghost">Spook</Button>
                        <Button variant="link">Link</Button>
                        <Button variant="destructive">Verwijderen</Button>
                    </Demo>
                    <Demo title="Button: maten en staten">
                        <Button size="xs">Extra klein</Button>
                        <Button size="sm">Klein</Button>
                        <Button size="lg">Groot</Button>
                        <Button size="icon" aria-label="Toevoegen">
                            <PlusIcon />
                        </Button>
                        <Button disabled>Uitgeschakeld</Button>
                        <Button disabled>
                            <Spinner data-icon="inline-start" />
                            Bezig
                        </Button>
                    </Demo>
                    <Demo title="Button Group">
                        <ButtonGroup>
                            <Button variant="outline">Vorige</Button>
                            <Button variant="outline">Volgende</Button>
                        </ButtonGroup>
                        <ButtonGroup>
                            <ButtonGroupText>Boekjaar</ButtonGroupText>
                            <Button variant="outline">2026-2027</Button>
                            <ButtonGroupSeparator />
                            <Button variant="outline" size="icon" aria-label="Meer boekjaren">
                                <ChevronDownIcon />
                            </Button>
                        </ButtonGroup>
                    </Demo>
                    <Demo title="Toggle en Toggle Group">
                        <Toggle aria-label="Vet">
                            <BoldIcon />
                        </Toggle>
                        <Toggle variant="outline" aria-label="Cursief" defaultPressed>
                            <ItalicIcon />
                        </Toggle>
                        <Toggle aria-label="Onderstrepen" disabled>
                            <UnderlineIcon />
                        </Toggle>
                        <ToggleGroup variant="outline" aria-label="Weergave" defaultValue={['maand']}>
                            <ToggleGroupItem value="maand">Maand</ToggleGroupItem>
                            <ToggleGroupItem value="kwartaal">Kwartaal</ToggleGroupItem>
                            <ToggleGroupItem value="jaar">Jaar</ToggleGroupItem>
                        </ToggleGroup>
                    </Demo>
                    <Demo title="Kbd">
                        <KbdGroup>
                            <Kbd>Ctrl</Kbd>
                            <Kbd>K</Kbd>
                        </KbdGroup>
                        <span className="text-sm text-muted-foreground">
                            <Kbd>Enter</Kbd> voegt een regel toe
                        </span>
                    </Demo>
                </Section>

                <Section id="g-formulieren" title="Formulieren">
                    <Demo title="Input, Textarea en Field">
                        <FieldGroup>
                            <Field>
                                <FieldLabel htmlFor="g-naam">Naam</FieldLabel>
                                <Input id="g-naam" placeholder="Studievereniging Voorbeeld" />
                                <FieldDescription>Zoals in de statuten.</FieldDescription>
                            </Field>
                            <Field data-invalid>
                                <FieldLabel htmlFor="g-iban">IBAN</FieldLabel>
                                <Input
                                    id="g-iban"
                                    defaultValue="NL00 TEST"
                                    aria-invalid
                                    aria-describedby="g-iban-error"
                                />
                                <FieldError id="g-iban-error">Vul een geldig IBAN in.</FieldError>
                            </Field>
                            <Field>
                                <FieldLabel htmlFor="g-uit">Uitgeschakeld</FieldLabel>
                                <Input id="g-uit" disabled defaultValue="Alleen lezen" />
                            </Field>
                            <Field>
                                <FieldLabel htmlFor="g-memo">Reden</FieldLabel>
                                <Textarea id="g-memo" placeholder="Waarom deze boeking" />
                            </Field>
                        </FieldGroup>
                    </Demo>
                    <Demo title="Input Group">
                        <InputGroup>
                            <InputGroupAddon>
                                <SearchIcon />
                            </InputGroupAddon>
                            <InputGroupInput aria-label="Zoeken in de demo" placeholder="Zoeken" />
                        </InputGroup>
                        <InputGroup>
                            <InputGroupInput aria-label="E-mail" placeholder="bestuur" />
                            <InputGroupAddon align="inline-end">@example.org</InputGroupAddon>
                        </InputGroup>
                        <InputGroup>
                            <InputGroupInput aria-label="Inloglink" readOnly defaultValue="app.opencash.nl/sign-in" />
                            <InputGroupAddon align="inline-end">
                                <InputGroupButton aria-label="Kopiëren">
                                    <MailIcon />
                                </InputGroupButton>
                            </InputGroupAddon>
                        </InputGroup>
                    </Demo>
                    <Demo title="Checkbox, Radio Group en Switch">
                        <FieldGroup>
                            <Field orientation="horizontal">
                                <Checkbox id="g-c1" defaultChecked />
                                <FieldLabel htmlFor="g-c1">Aangevinkt</FieldLabel>
                            </Field>
                            <Field orientation="horizontal">
                                <Checkbox id="g-c2" disabled />
                                <FieldLabel htmlFor="g-c2">Uitgeschakeld</FieldLabel>
                            </Field>
                            <Field orientation="horizontal" data-invalid>
                                <Checkbox id="g-c3" aria-invalid />
                                <FieldLabel htmlFor="g-c3">Ongeldig</FieldLabel>
                            </Field>
                            <FieldSet>
                                <FieldLegend variant="label">Btw-aangifte</FieldLegend>
                                <RadioGroup defaultValue="kwartaal" aria-label="Btw-aangifte">
                                    {['maand', 'kwartaal'].map((value) => (
                                        <Field key={value} orientation="horizontal">
                                            <RadioGroupItem
                                                id={`g-r-${value}`}
                                                value={value}
                                                disabled={value === 'maand'}
                                            />
                                            <FieldLabel htmlFor={`g-r-${value}`} className="font-normal">
                                                {value}
                                            </FieldLabel>
                                        </Field>
                                    ))}
                                </RadioGroup>
                            </FieldSet>
                            <Field orientation="horizontal">
                                <Switch id="g-s1" defaultChecked />
                                <FieldLabel htmlFor="g-s1">Aan</FieldLabel>
                            </Field>
                            <Field orientation="horizontal">
                                <Switch id="g-s2" disabled />
                                <FieldLabel htmlFor="g-s2">Uitgeschakeld</FieldLabel>
                            </Field>
                        </FieldGroup>
                    </Demo>
                    <Demo title="Select, Slider en Input OTP">
                        <FieldGroup>
                            <Field>
                                <FieldLabel htmlFor="g-select">Kostenplaats</FieldLabel>
                                <Select
                                    defaultValue="algemeen"
                                    items={[
                                        { value: 'algemeen', label: 'Algemeen' },
                                        { value: 'almanak', label: 'Almanakcommissie' },
                                    ]}
                                >
                                    <SelectTrigger id="g-select" className="w-56">
                                        <SelectValue />
                                    </SelectTrigger>
                                    <SelectContent>
                                        <SelectItem value="algemeen">Algemeen</SelectItem>
                                        <SelectItem value="almanak">Almanakcommissie</SelectItem>
                                    </SelectContent>
                                </Select>
                            </Field>
                            <Field>
                                <FieldLabel htmlFor="g-select-off">Uitgeschakeld</FieldLabel>
                                <Select disabled items={[{ value: 'x', label: 'Algemeen' }]} defaultValue="x">
                                    <SelectTrigger id="g-select-off" className="w-56">
                                        <SelectValue />
                                    </SelectTrigger>
                                    <SelectContent>
                                        <SelectItem value="x">Algemeen</SelectItem>
                                    </SelectContent>
                                </Select>
                            </Field>
                            <Field>
                                <FieldLabel id="g-slider-label">Waarschuwen bij</FieldLabel>
                                <Slider defaultValue={[80]} aria-labelledby="g-slider-label" />
                            </Field>
                            <Field>
                                <FieldLabel htmlFor="g-otp">Code</FieldLabel>
                                <InputOTP id="g-otp" maxLength={6} aria-label="Code">
                                    <InputOTPGroup>
                                        <InputOTPSlot index={0} />
                                        <InputOTPSlot index={1} />
                                        <InputOTPSlot index={2} />
                                    </InputOTPGroup>
                                    <InputOTPSeparator />
                                    <InputOTPGroup>
                                        <InputOTPSlot index={3} />
                                        <InputOTPSlot index={4} />
                                        <InputOTPSlot index={5} />
                                    </InputOTPGroup>
                                </InputOTP>
                            </Field>
                        </FieldGroup>
                    </Demo>
                </Section>

                <Section id="g-weergave" title="Weergave">
                    <Demo title="Badge">
                        <Badge>Standaard</Badge>
                        <Badge variant="secondary">Secundair</Badge>
                        <Badge variant="outline">Omlijnd</Badge>
                        <Badge variant="destructive">Fout</Badge>
                        <Badge className="bg-brand-accent text-on-brand-accent">Over budget</Badge>
                    </Demo>
                    <Demo title="Avatar, Skeleton, Spinner en Progress">
                        <Avatar>
                            <AvatarFallback>SP</AvatarFallback>
                        </Avatar>
                        <div className="flex flex-col gap-2">
                            <Skeleton className="h-4 w-40" />
                            <Skeleton className="h-4 w-24" />
                        </div>
                        <Spinner />
                        <Progress value={57} aria-label="57% gebruikt" className="w-40" />
                    </Demo>
                    <Card>
                        <CardHeader>
                            <CardTitle className="text-base">Card</CardTitle>
                            <CardDescription>Kop, inhoud en voet.</CardDescription>
                            <CardAction>
                                <Button variant="outline" size="sm">
                                    Actie
                                </Button>
                            </CardAction>
                        </CardHeader>
                        <CardContent>Inhoud van de kaart.</CardContent>
                        <CardFooter>
                            <Button size="sm">Opslaan</Button>
                        </CardFooter>
                    </Card>
                    <Demo title="Item">
                        <Item variant="outline" className="w-full">
                            <ItemMedia variant="icon">
                                <FileTextIcon />
                            </ItemMedia>
                            <ItemContent>
                                <ItemTitle>factuur-2026-118.pdf</ItemTitle>
                                <ItemDescription>Gekoppeld aan 2026-0025</ItemDescription>
                            </ItemContent>
                            <ItemActions>
                                <Button size="sm" variant="outline">
                                    Openen
                                </Button>
                            </ItemActions>
                        </Item>
                        <Item variant="muted" size="sm" className="w-full">
                            <ItemContent>
                                <ItemTitle>Gedempt, klein</ItemTitle>
                            </ItemContent>
                        </Item>
                    </Demo>
                    <Demo title="Empty">
                        <Empty className="w-full border border-dashed">
                            <EmptyHeader>
                                <EmptyMedia variant="icon">
                                    <InboxIcon />
                                </EmptyMedia>
                                <EmptyTitle>Niets te koppelen</EmptyTitle>
                                <EmptyDescription>Nieuwe documenten verschijnen hier.</EmptyDescription>
                            </EmptyHeader>
                            <EmptyContent>
                                <Button size="sm">Uploaden</Button>
                            </EmptyContent>
                        </Empty>
                    </Demo>
                    <Demo title="Separator, Aspect Ratio en Scroll Area">
                        <div className="flex h-6 items-center gap-3 text-sm">
                            Links
                            <Separator orientation="vertical" />
                            Rechts
                        </div>
                        <div className="w-32">
                            <AspectRatio ratio={16 / 9} className="rounded-md bg-muted" />
                        </div>
                        <ScrollArea
                            className="h-24 w-48 rounded-md border"
                            tabIndex={0}
                            aria-label="Lijst met boekjaren"
                        >
                            <ul className="p-3 text-sm">
                                {['2026-2027', '2025-2026', '2024-2025', '2023-2024', '2022-2023', '2021-2022'].map(
                                    (year) => (
                                        <li key={year} className="py-1">
                                            {year}
                                        </li>
                                    ),
                                )}
                            </ul>
                        </ScrollArea>
                    </Demo>
                    <Demo title="Chart">
                        <ChartContainer
                            config={chartConfig}
                            className="h-48 w-full"
                            role="figure"
                            aria-label="Begroot en werkelijk per maand"
                        >
                            <BarChart accessibilityLayer data={chartData}>
                                <CartesianGrid vertical={false} />
                                <XAxis dataKey="maand" tickLine={false} axisLine={false} />
                                <ChartTooltip content={<ChartTooltipContent />} />
                                <Bar dataKey="begroot" fill="var(--color-begroot)" radius={4} />
                                <Bar dataKey="werkelijk" fill="var(--color-werkelijk)" radius={4} />
                            </BarChart>
                        </ChartContainer>
                    </Demo>
                    <Demo title="Carousel">
                        <Carousel className="mx-12 w-40">
                            <CarouselContent>
                                {['Bon 1', 'Bon 2', 'Bon 3'].map((name) => (
                                    <CarouselItem key={name}>
                                        <div className="flex aspect-square items-center justify-center rounded-md border text-sm">
                                            {name}
                                        </div>
                                    </CarouselItem>
                                ))}
                            </CarouselContent>
                            <CarouselPrevious />
                            <CarouselNext />
                        </Carousel>
                    </Demo>
                    <Demo title="Pagination">
                        <Pagination>
                            <PaginationContent>
                                <PaginationItem>
                                    <PaginationPrevious href="#g-weergave" />
                                </PaginationItem>
                                <PaginationItem>
                                    <PaginationLink href="#g-weergave">1</PaginationLink>
                                </PaginationItem>
                                <PaginationItem>
                                    <PaginationLink href="#g-weergave">2</PaginationLink>
                                </PaginationItem>
                                <PaginationItem>
                                    <PaginationEllipsis />
                                </PaginationItem>
                                <PaginationItem>
                                    <PaginationNext href="#g-weergave" />
                                </PaginationItem>
                            </PaginationContent>
                        </Pagination>
                    </Demo>
                </Section>

                <Section id="g-indeling" title="Indeling en navigatie">
                    <Demo title="Accordion">
                        <Accordion className="w-full">
                            <AccordionItem value="a">
                                <AccordionTrigger>Wat is een memoriaal?</AccordionTrigger>
                                <AccordionContent>
                                    Een boeking met debet en credit, voor wat geen geld in of uit is.
                                </AccordionContent>
                            </AccordionItem>
                            <AccordionItem value="b">
                                <AccordionTrigger>Wat is een kostenplaats?</AccordionTrigger>
                                <AccordionContent>Een kostenplaats in hetzelfde grootboek.</AccordionContent>
                            </AccordionItem>
                        </Accordion>
                    </Demo>
                    <Demo title="Collapsible en Tabs">
                        <Collapsible className="w-full">
                            <CollapsibleTrigger render={<Button variant="outline" size="sm" />}>
                                Meer tonen
                            </CollapsibleTrigger>
                            <CollapsibleContent className="pt-2 text-sm">Extra regels.</CollapsibleContent>
                        </Collapsible>
                        <Tabs defaultValue="a" className="w-full">
                            <TabsList>
                                <TabsTrigger value="a">Register</TabsTrigger>
                                <TabsTrigger value="b">Jaaroverzicht</TabsTrigger>
                                <TabsTrigger value="c" disabled>
                                    Uit
                                </TabsTrigger>
                            </TabsList>
                            <TabsContent value="a" className="text-sm">
                                Inhoud van het eerste tabblad.
                            </TabsContent>
                            <TabsContent value="b" className="text-sm">
                                Inhoud van het tweede tabblad.
                            </TabsContent>
                        </Tabs>
                    </Demo>
                    <Demo title="Navigation Menu en Menubar">
                        <NavigationMenu>
                            <NavigationMenuList>
                                <NavigationMenuItem>
                                    <NavigationMenuTrigger>Rapporten</NavigationMenuTrigger>
                                    <NavigationMenuContent>
                                        <NavigationMenuLink href="#g-indeling">Balans</NavigationMenuLink>
                                    </NavigationMenuContent>
                                </NavigationMenuItem>
                                <NavigationMenuItem>
                                    <NavigationMenuLink href="#g-indeling">Help</NavigationMenuLink>
                                </NavigationMenuItem>
                            </NavigationMenuList>
                        </NavigationMenu>
                        <Menubar>
                            <MenubarMenu>
                                <MenubarTrigger>Bestand</MenubarTrigger>
                                <MenubarContent>
                                    <MenubarItem>Nieuw</MenubarItem>
                                    <MenubarSeparator />
                                    <MenubarItem disabled>Afdrukken</MenubarItem>
                                </MenubarContent>
                            </MenubarMenu>
                            <MenubarMenu>
                                <MenubarTrigger>Weergave</MenubarTrigger>
                                <MenubarContent>
                                    <MenubarItem>Inzoomen</MenubarItem>
                                </MenubarContent>
                            </MenubarMenu>
                        </Menubar>
                    </Demo>
                    <Demo title="Resizable">
                        <ResizablePanelGroup orientation="horizontal" className="min-h-24 w-full rounded-lg border">
                            <ResizablePanel defaultSize="50%">
                                <div className="flex h-full items-center justify-center p-4 text-sm">Document</div>
                            </ResizablePanel>
                            <ResizableHandle withHandle aria-label="Breedte aanpassen" />
                            <ResizablePanel defaultSize="50%">
                                <div className="flex h-full items-center justify-center p-4 text-sm">Formulier</div>
                            </ResizablePanel>
                        </ResizablePanelGroup>
                    </Demo>
                </Section>

                <Section id="g-lagen" title="Lagen">
                    <Demo title="Dialog, Alert Dialog, Sheet en Drawer">
                        <Dialog>
                            <DialogTrigger render={<Button variant="outline" />}>Dialog openen</DialogTrigger>
                            <DialogContent>
                                <DialogHeader>
                                    <DialogTitle>Kostenplaats hernoemen</DialogTitle>
                                    <DialogDescription>De naam verandert overal.</DialogDescription>
                                </DialogHeader>
                                <DialogFooter>
                                    <DialogClose render={<Button variant="outline" />}>Annuleren</DialogClose>
                                    <Button>Opslaan</Button>
                                </DialogFooter>
                            </DialogContent>
                        </Dialog>
                        <AlertDialog>
                            <AlertDialogTrigger render={<Button variant="outline" />}>
                                Alert Dialog openen
                            </AlertDialogTrigger>
                            <AlertDialogContent>
                                <AlertDialogHeader>
                                    <AlertDialogTitle>Boekjaar afsluiten?</AlertDialogTitle>
                                    <AlertDialogDescription>
                                        Daarna kan alleen de penningmeester het heropenen.
                                    </AlertDialogDescription>
                                </AlertDialogHeader>
                                <AlertDialogFooter>
                                    <AlertDialogCancel>Annuleren</AlertDialogCancel>
                                    <AlertDialogAction>Afsluiten</AlertDialogAction>
                                </AlertDialogFooter>
                            </AlertDialogContent>
                        </AlertDialog>
                        <Sheet>
                            <SheetTrigger render={<Button variant="outline" />}>Sheet openen</SheetTrigger>
                            <SheetContent>
                                <SheetHeader>
                                    <SheetTitle>Filters</SheetTitle>
                                    <SheetDescription>Kies periode en kostenplaats.</SheetDescription>
                                </SheetHeader>
                            </SheetContent>
                        </Sheet>
                        <Drawer>
                            <DrawerTrigger render={<Button variant="outline" />}>Drawer openen</DrawerTrigger>
                            <DrawerContent>
                                <DrawerHeader>
                                    <DrawerTitle>Bon toevoegen</DrawerTitle>
                                    <DrawerDescription>Maak een foto of kies een bestand.</DrawerDescription>
                                </DrawerHeader>
                                <DrawerFooter>
                                    <DrawerClose render={<Button variant="outline" />}>Sluiten</DrawerClose>
                                </DrawerFooter>
                            </DrawerContent>
                        </Drawer>
                    </Demo>
                    <Demo title="Popover, Hover Card en Tooltip">
                        <Popover>
                            <PopoverTrigger render={<Button variant="outline" />}>Popover openen</PopoverTrigger>
                            <PopoverContent>Korte uitleg in een popover.</PopoverContent>
                        </Popover>
                        <HoverCard>
                            <HoverCardTrigger render={<Button variant="link" />}>Hover Card</HoverCardTrigger>
                            <HoverCardContent>RGS-code BLimKasKas: kas.</HoverCardContent>
                        </HoverCard>
                        <Tooltip>
                            <TooltipTrigger render={<Button variant="outline" size="icon" aria-label="Instellingen" />}>
                                <SettingsIcon />
                            </TooltipTrigger>
                            <TooltipContent>Instellingen</TooltipContent>
                        </Tooltip>
                    </Demo>
                    <Demo title="Dropdown Menu en Context Menu">
                        <DropdownMenu>
                            <DropdownMenuTrigger render={<Button variant="outline" />}>Menu openen</DropdownMenuTrigger>
                            <DropdownMenuContent>
                                <DropdownMenuLabel>Boeking</DropdownMenuLabel>
                                <DropdownMenuItem>Kopiëren</DropdownMenuItem>
                                <DropdownMenuItem disabled>Corrigeren</DropdownMenuItem>
                                <DropdownMenuSeparator />
                                <DropdownMenuCheckboxItem checked>Gecorrigeerde tonen</DropdownMenuCheckboxItem>
                            </DropdownMenuContent>
                        </DropdownMenu>
                        <ContextMenu>
                            <ContextMenuTrigger className="flex h-16 w-48 items-center justify-center rounded-md border border-dashed text-sm">
                                Rechtsklik hier
                            </ContextMenuTrigger>
                            <ContextMenuContent>
                                <ContextMenuItem>Openen</ContextMenuItem>
                                <ContextMenuItem>Kopiëren</ContextMenuItem>
                            </ContextMenuContent>
                        </ContextMenu>
                    </Demo>
                    <Demo title="Command en Toast">
                        <Button variant="outline" onClick={() => setCommandOpen(true)}>
                            Command openen <Kbd>Ctrl K</Kbd>
                        </Button>
                        <CommandDialog
                            open={commandOpen}
                            onOpenChange={setCommandOpen}
                            title="Snel naar"
                            description="Zoek een scherm"
                        >
                            <Command>
                                <CommandInput placeholder="Typ een scherm" />
                                <CommandList>
                                    <CommandEmpty>Niets gevonden.</CommandEmpty>
                                    <CommandGroup heading="Schermen">
                                        <CommandItem>Overzicht</CommandItem>
                                        <CommandItem>Rapporten</CommandItem>
                                    </CommandGroup>
                                </CommandList>
                            </Command>
                        </CommandDialog>
                        <Button
                            variant="outline"
                            onClick={() =>
                                toast.add({ title: 'Opgeslagen', description: 'De kostenplaats heet nu Almanak.' })
                            }
                        >
                            Toast tonen
                        </Button>
                    </Demo>
                </Section>

                <Section id="g-gesprek" title="Berichten en voortgang">
                    <Demo title="Message en Bubble">
                        <MessageGroup className="w-full">
                            <Message>
                                <MessageContent>
                                    <Bubble>
                                        <BubbleContent>Is de bon van de borrel binnen?</BubbleContent>
                                    </Bubble>
                                </MessageContent>
                            </Message>
                            <Message align="end">
                                <MessageContent>
                                    <Bubble align="end">
                                        <BubbleContent>Ja, hij staat bij Nog te koppelen.</BubbleContent>
                                    </Bubble>
                                </MessageContent>
                            </Message>
                        </MessageGroup>
                    </Demo>
                    <Demo title="Attachment">
                        {(['idle', 'uploading', 'error', 'done'] as const).map((state) => (
                            <Attachment key={state} state={state}>
                                <AttachmentMedia>
                                    {state === 'uploading' ? <Spinner /> : <FileTextIcon />}
                                </AttachmentMedia>
                                <AttachmentContent>
                                    <AttachmentTitle>bon.pdf</AttachmentTitle>
                                    <AttachmentDescription>{state}</AttachmentDescription>
                                </AttachmentContent>
                            </Attachment>
                        ))}
                    </Demo>
                    <Demo title="Marker en Trace">
                        <Marker variant="separator">
                            <MarkerContent>Oktober</MarkerContent>
                        </Marker>
                        <Marker variant="border">
                            <MarkerContent>Met rand</MarkerContent>
                        </Marker>
                        <Trace>
                            <TraceLine>
                                <TraceTitle>Afschrift gelezen</TraceTitle>
                            </TraceLine>
                            <TraceLine status="running">
                                <TraceTitle>Regels koppelen</TraceTitle>
                            </TraceLine>
                            <TraceLine status="pending">
                                <TraceTitle>Saldo controleren</TraceTitle>
                            </TraceLine>
                        </Trace>
                    </Demo>
                    <Demo title="Code Block">
                        <CodeBlock className="w-full">
                            <CodeBlockHeader>
                                <CodeBlockTitle>DNS-TXT-record</CodeBlockTitle>
                                <CodeBlockCopyButton value="opencash-verify=voorbeeld" />
                            </CodeBlockHeader>
                            <CodeBlockContent>opencash-verify=voorbeeld</CodeBlockContent>
                        </CodeBlock>
                    </Demo>
                </Section>
            </div>
        </Toaster>
    );
}
