// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { router, usePage } from '@inertiajs/react';
import { CheckCheckIcon, CircleAlertIcon, CircleCheckIcon, RefreshCwIcon } from 'lucide-react';
import { useState } from 'react';

import { DatePicker } from '@/components/DatePicker';
import { SettingsLayout } from '@/components/settings-layout';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import {
    Combobox,
    ComboboxChip,
    ComboboxChips,
    ComboboxChipsInput,
    ComboboxContent,
    ComboboxItem,
    ComboboxList,
    useComboboxAnchor,
} from '@/components/ui/combobox';
import { Field, FieldDescription, FieldLabel } from '@/components/ui/field';
import {
    Select,
    SelectContent,
    SelectGroup,
    SelectItem,
    SelectLabel,
    SelectTrigger,
    SelectValue,
} from '@/components/ui/select';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useFormat, useMessages, validationMessage } from '@/lang';
import { useVerenigingSections } from '@/lib/settings-sections';

type MappedRole = 'bestuur' | 'kascommissie';
type ProposedRole = 'penningmeester' | MappedRole;

/** A Congressus group or folder; a group has the dates it runs. */
interface Source {
    id: number;
    name: string;
    start?: string | null;
    end?: string | null;
}

interface Mapping {
    id: number;
    label: string;
    kind: MappedRole;
    /** A folder, whose current group counts. */
    folder: boolean;
    /** The functions that propose the penningmeester. */
    functions: string[];
    /** For the penningmeester, the functions of a bestuur mapping's current members to pick from. */
    choices: string[] | null;
    /** For the penningmeester, the group of a new year that takes over from a mapped group. */
    suggestion: Source | null;
}

interface Proposal {
    id: number;
    name: string;
    kind: ProposedRole;
    startsOn: string | null;
    /** OpenCash knows the member as a user; otherwise confirming sends an invitation. */
    known: boolean;
    byEmail: boolean;
}

/** A confirmed role whose membership in Congressus ended; the role stays until a person changes it. */
interface Ended {
    id: number;
    name: string;
    kind: ProposedRole;
    endedOn: string | null;
}

type Props = {
    connected: boolean;
    canMap: boolean;
    canAppoint: boolean;
    mappings: Mapping[];
    proposals: Proposal[];
    ended: Ended[];
    sources: { groups: Source[]; folders: Source[] } | null;
    /** Why Congressus gave no list, as a validation key. */
    error: string | null;
    errors: Partial<Record<'source' | 'kind' | 'function' | 'sync' | 'proposal' | 'appointed_on', string>>;
};

const page = '/settings/users/congressus-roles';

// The Congressus groups and folders that propose roles, and the proposals a person confirms (#56).
export default function CongressusRoles({
    connected,
    canMap,
    canAppoint,
    mappings,
    proposals,
    ended,
    sources,
    error,
    errors,
}: Props) {
    const t = useMessages();
    const format = useFormat();
    const sections = useVerenigingSections();
    const flash = usePage().flash;
    const proposed = flash.proposed as number | undefined;
    const confirmed = flash.confirmed as number | undefined;
    const problem = error ?? errors.sync ?? errors.proposal ?? errors.source ?? errors.function;
    const decides = (proposal: Proposal) => (proposal.kind === 'penningmeester' ? canAppoint : canMap);

    return (
        <SettingsLayout
            title={t.settings.vereniging.title}
            crumbs={[
                { href: '/settings/users', label: t.settings.vereniging.sections.gebruikers },
                { label: t.congressusRoles.title },
            ]}
            sections={sections}
            current="/settings/users"
            wide
            action={
                canMap &&
                connected && (
                    <Button variant="outline" onClick={() => router.post(`${page}/sync`)}>
                        <RefreshCwIcon data-icon="inline-start" />
                        {t.congressusRoles.sync}
                    </Button>
                )
            }
        >
            <h2 className="text-lg font-semibold">{t.congressusRoles.title}</h2>
            {!connected && (
                <Alert>
                    <CircleAlertIcon />
                    <AlertDescription>{t.congressusRoles.notConnected}</AlertDescription>
                </Alert>
            )}
            {problem && (
                <Alert variant="destructive">
                    <CircleAlertIcon />
                    <AlertDescription>{validationMessage(t, problem)}</AlertDescription>
                </Alert>
            )}
            {confirmed !== undefined && (
                <Alert>
                    <CircleCheckIcon />
                    <AlertDescription>
                        {t.congressusRoles.confirmedAll(confirmed, (flash.open as number | undefined) ?? 0)}
                    </AlertDescription>
                </Alert>
            )}
            {mappings.map(
                (mapping) =>
                    mapping.suggestion && (
                        <Alert key={`suggestion-${mapping.id}`}>
                            <CircleAlertIcon />
                            <AlertDescription className="flex flex-wrap items-center gap-2">
                                {t.congressusRoles.suggest(mapping.suggestion.name, mapping.label)}
                                <Button
                                    size="sm"
                                    variant="outline"
                                    onClick={() =>
                                        router.put(`${page}/${mapping.id}`, {
                                            group_id: mapping.suggestion?.id ?? null,
                                        })
                                    }
                                >
                                    {t.congressusRoles.add}
                                </Button>
                            </AlertDescription>
                        </Alert>
                    ),
            )}
            {ended.map((role) => (
                <Alert key={role.id}>
                    <CircleAlertIcon />
                    <AlertDescription>
                        {t.congressusRoles.ended(
                            role.name,
                            t.roles[role.kind],
                            role.endedOn ? format.date(role.endedOn) : '',
                        )}
                    </AlertDescription>
                </Alert>
            ))}
            {proposed !== undefined && (
                <Alert>
                    <CircleCheckIcon />
                    <AlertDescription>{t.congressusRoles.proposed(proposed)}</AlertDescription>
                </Alert>
            )}

            <div className="flex flex-wrap items-center justify-between gap-2">
                <h3 id="proposals" className="text-base font-medium">
                    {t.congressusRoles.proposals}
                </h3>
                {proposals.filter(decides).length > 1 && (
                    <Button size="sm" onClick={() => router.post('/settings/users/role-proposals/confirmation')}>
                        <CheckCheckIcon data-icon="inline-start" />
                        {t.congressusRoles.confirmAll}
                    </Button>
                )}
            </div>
            <Table aria-labelledby="proposals">
                <TableHeader>
                    <TableRow>
                        <TableHead>{t.common.name}</TableHead>
                        <TableHead className="hidden sm:table-cell">{t.congressusRoles.kind}</TableHead>
                        <TableHead className="hidden sm:table-cell">{t.congressusRoles.since}</TableHead>
                        <TableHead className="text-right">
                            <span className="sr-only">{t.congressusRoles.confirm}</span>
                        </TableHead>
                    </TableRow>
                </TableHeader>
                <TableBody>
                    {proposals.length === 0 && (
                        <TableRow>
                            <TableCell colSpan={4} className="text-muted-foreground">
                                {t.congressusRoles.noProposals}
                            </TableCell>
                        </TableRow>
                    )}
                    {proposals.map((proposal) => (
                        <ProposalRow key={proposal.id} proposal={proposal} decides={decides(proposal)} />
                    ))}
                </TableBody>
            </Table>

            <Table>
                <TableCaption className="text-left text-base font-medium text-foreground caption-top">
                    {t.congressusRoles.mappings}
                </TableCaption>
                <TableHeader>
                    <TableRow>
                        <TableHead>{t.congressusRoles.source}</TableHead>
                        <TableHead>{t.congressusRoles.kind}</TableHead>
                        <TableHead>{t.congressusRoles.function}</TableHead>
                        <TableHead className="text-right">
                            <span className="sr-only">{t.congressusRoles.remove}</span>
                        </TableHead>
                    </TableRow>
                </TableHeader>
                <TableBody>
                    {mappings.length === 0 && (
                        <TableRow>
                            <TableCell colSpan={4} className="text-muted-foreground">
                                {t.congressusRoles.noMappings}
                            </TableCell>
                        </TableRow>
                    )}
                    {mappings.map((mapping) => (
                        <TableRow key={mapping.id}>
                            <TableCell className="font-medium whitespace-normal">
                                {mapping.label}
                                <Badge variant="outline" className="ml-2">
                                    {mapping.folder ? t.congressusRoles.folder : t.congressusRoles.group}
                                </Badge>
                            </TableCell>
                            <TableCell>{t.roles[mapping.kind]}</TableCell>
                            <TableCell>
                                {mapping.choices ? (
                                    <FunctionPicker mapping={mapping} choices={mapping.choices} />
                                ) : (
                                    mapping.functions.join(', ')
                                )}
                            </TableCell>
                            <TableCell className="text-right">
                                {canMap && (
                                    <Button
                                        variant="ghost"
                                        size="sm"
                                        onClick={() => router.delete(`${page}/${mapping.id}`)}
                                    >
                                        {t.congressusRoles.remove}
                                    </Button>
                                )}
                            </TableCell>
                        </TableRow>
                    ))}
                </TableBody>
            </Table>

            {canMap && sources && <NewMapping sources={sources} />}
        </SettingsLayout>
    );
}

function ProposalRow({ proposal, decides }: { proposal: Proposal; decides: boolean }) {
    const t = useMessages();
    const format = useFormat();
    const [appointedOn, setAppointedOn] = useState(proposal.startsOn ?? '');
    const base = `/settings/users/role-proposals/${proposal.id}`;
    const kascommissie = proposal.kind === 'kascommissie';

    return (
        <TableRow>
            <TableCell className="font-medium whitespace-normal">
                {proposal.name}
                <span className="block font-normal text-muted-foreground sm:hidden">{t.roles[proposal.kind]}</span>
                {!proposal.known && (
                    <Badge variant="outline" className="ml-2">
                        {t.congressusRoles.invite}
                    </Badge>
                )}
                {proposal.byEmail && (
                    <Badge variant="outline" className="ml-2">
                        {t.congressusRoles.byEmail}
                    </Badge>
                )}
            </TableCell>
            <TableCell className="hidden sm:table-cell">{t.roles[proposal.kind]}</TableCell>
            <TableCell className="hidden sm:table-cell">
                {proposal.startsOn ? format.date(proposal.startsOn) : ''}
            </TableCell>
            <TableCell className="pr-0 text-right whitespace-normal sm:pr-2">
                {decides && (
                    <div className="flex flex-col items-end gap-2 sm:flex-row sm:flex-wrap sm:justify-end">
                        {kascommissie && (
                            <DatePicker
                                name={`appointed_on_${proposal.id}`}
                                label={t.congressusRoles.appointedOn}
                                defaultValue={proposal.startsOn ?? undefined}
                                onValue={setAppointedOn}
                            />
                        )}
                        <Button
                            size="sm"
                            onClick={() =>
                                router.post(
                                    `${base}/confirmation`,
                                    kascommissie && appointedOn ? { appointed_on: appointedOn } : {},
                                )
                            }
                        >
                            {t.congressusRoles.confirm}
                        </Button>
                        <Button size="sm" variant="ghost" onClick={() => router.post(`${base}/dismissal`)}>
                            {t.congressusRoles.dismiss}
                        </Button>
                    </div>
                )}
            </TableCell>
        </TableRow>
    );
}

function NewMapping({ sources }: { sources: { groups: Source[]; folders: Source[] } }) {
    const t = useMessages();
    const [source, setSource] = useState<string | null>(null);
    const [kind, setKind] = useState<MappedRole>('bestuur');
    const items = [
        ...sources.folders.map((folder) => ({ value: `folder:${folder.id}`, label: folder.name })),
        ...sources.groups.map((group) => ({ value: `group:${group.id}`, label: group.name })),
    ];
    const kinds = [
        { value: 'bestuur', label: t.roles.bestuur },
        { value: 'kascommissie', label: t.roles.kascommissie },
    ];
    const submit = () => {
        if (!source) {
            return;
        }
        const [by, id] = source.split(':');
        router.post(page, {
            [by === 'folder' ? 'folder_id' : 'group_id']: Number(id),
            kind,
        });
    };

    return (
        <div className="flex flex-wrap items-end gap-3">
            <Field className="w-72">
                <FieldLabel htmlFor="mapping-source">{t.congressusRoles.source}</FieldLabel>
                <Select items={items} value={source} onValueChange={(picked) => setSource(picked as string)}>
                    <SelectTrigger id="mapping-source">
                        <SelectValue placeholder={t.congressusRoles.pick} />
                    </SelectTrigger>
                    <SelectContent>
                        {sources.folders.length > 0 && (
                            <SelectGroup>
                                <SelectLabel>{t.congressusRoles.folder}</SelectLabel>
                                {sources.folders.map((folder) => (
                                    <SelectItem key={`folder:${folder.id}`} value={`folder:${folder.id}`}>
                                        {folder.name}
                                    </SelectItem>
                                ))}
                            </SelectGroup>
                        )}
                        {sources.groups.length > 0 && (
                            <SelectGroup>
                                <SelectLabel>{t.congressusRoles.group}</SelectLabel>
                                {sources.groups.map((group) => (
                                    <SelectItem key={`group:${group.id}`} value={`group:${group.id}`}>
                                        {group.name}
                                        <Dates source={group} />
                                    </SelectItem>
                                ))}
                            </SelectGroup>
                        )}
                    </SelectContent>
                </Select>
            </Field>
            <Field className="w-48">
                <FieldLabel htmlFor="mapping-kind">{t.congressusRoles.kind}</FieldLabel>
                <Select items={kinds} value={kind} onValueChange={(picked) => setKind(picked as MappedRole)}>
                    <SelectTrigger id="mapping-kind">
                        <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                        {kinds.map((item) => (
                            <SelectItem key={item.value} value={item.value}>
                                {item.label}
                            </SelectItem>
                        ))}
                    </SelectContent>
                </Select>
            </Field>
            <Button disabled={!source} onClick={submit}>
                {t.congressusRoles.add}
            </Button>
        </div>
    );
}

/** When a group runs, after its name. */
function Dates({ source }: { source: Source }) {
    const t = useMessages();
    const format = useFormat();
    if (!source.start) {
        return null;
    }

    return (
        <span className="text-muted-foreground">
            {source.end
                ? `${format.date(source.start)} – ${format.date(source.end)}`
                : `${t.congressusRoles.from} ${format.date(source.start)}`}
        </span>
    );
}

/** Picks the functions of a bestuur mapping that propose the penningmeester, saved on each change. */
function FunctionPicker({ mapping, choices }: { mapping: Mapping; choices: string[] }) {
    const t = useMessages();
    const anchor = useComboboxAnchor();
    const id = `mapping-functions-${mapping.id}`;

    return (
        <Field className="w-full min-w-44 max-w-64">
            <FieldLabel htmlFor={id} className="sr-only">
                {t.congressusRoles.function}
            </FieldLabel>
            <Combobox
                items={choices}
                multiple
                value={mapping.functions}
                onValueChange={(picked: string[]) =>
                    router.put(`${page}/${mapping.id}`, { functions: picked }, { preserveScroll: true })
                }
            >
                <ComboboxChips ref={anchor}>
                    {mapping.functions.map((picked) => (
                        <ComboboxChip key={picked}>{picked}</ComboboxChip>
                    ))}
                    <ComboboxChipsInput id={id} placeholder={t.congressusRoles.pickFunctions} />
                </ComboboxChips>
                <ComboboxContent anchor={anchor}>
                    <ComboboxList>
                        {(choice: string) => (
                            <ComboboxItem key={choice} value={choice}>
                                {choice}
                            </ComboboxItem>
                        )}
                    </ComboboxList>
                </ComboboxContent>
            </Combobox>
            <FieldDescription className="sr-only">{t.congressusRoles.functionHint}</FieldDescription>
        </Field>
    );
}
