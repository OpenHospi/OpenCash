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
import { Field, FieldDescription, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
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

interface Source {
    id: number;
    name: string;
}

interface Mapping {
    id: number;
    label: string;
    kind: MappedRole;
    /** A folder, whose group of every year counts. */
    folder: boolean;
    function: string | null;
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
            crumbs={[{ href: '/settings/users', label: t.settings.vereniging.sections.gebruikers }]}
            sections={sections}
            current="/settings/users"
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

            <Table>
                <TableCaption className="text-left text-base font-medium text-foreground caption-top">
                    <div className="flex flex-wrap items-center justify-between gap-2">
                        {t.congressusRoles.proposals}
                        {proposals.filter(decides).length > 1 && (
                            <Button
                                size="sm"
                                onClick={() => router.post('/settings/users/role-proposals/confirmation')}
                            >
                                <CheckCheckIcon data-icon="inline-start" />
                                {t.congressusRoles.confirmAll}
                            </Button>
                        )}
                    </div>
                </TableCaption>
                <TableHeader>
                    <TableRow>
                        <TableHead>{t.common.name}</TableHead>
                        <TableHead>{t.congressusRoles.kind}</TableHead>
                        <TableHead>{t.congressusRoles.since}</TableHead>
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
                            <TableCell className="font-medium">
                                {mapping.label}
                                <Badge variant="outline" className="ml-2">
                                    {mapping.folder ? t.congressusRoles.folder : t.congressusRoles.group}
                                </Badge>
                            </TableCell>
                            <TableCell>{t.roles[mapping.kind]}</TableCell>
                            <TableCell>{mapping.function ?? ''}</TableCell>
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
            <TableCell className="font-medium">
                {proposal.name}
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
            <TableCell>{t.roles[proposal.kind]}</TableCell>
            <TableCell>{proposal.startsOn ? format.date(proposal.startsOn) : ''}</TableCell>
            <TableCell className="text-right">
                {decides && (
                    <div className="flex flex-wrap items-end justify-end gap-2">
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
    const [fn, setFn] = useState('');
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
            ...(kind === 'bestuur' && fn.trim() !== '' && { function: fn.trim() }),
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
            {kind === 'bestuur' && (
                <Field className="w-56">
                    <FieldLabel htmlFor="mapping-function">{t.congressusRoles.function}</FieldLabel>
                    <Input id="mapping-function" value={fn} maxLength={255} onChange={(e) => setFn(e.target.value)} />
                    <FieldDescription className="sr-only">{t.congressusRoles.functionHint}</FieldDescription>
                </Field>
            )}
            <Button disabled={!source} onClick={submit}>
                {t.congressusRoles.add}
            </Button>
        </div>
    );
}
