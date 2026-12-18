// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { useForm } from '@inertiajs/react';
import { InfoIcon } from 'lucide-react';

import { type AccountKind, KindBadge } from '@/components/account-link';
import { NumberedSelect } from '@/components/numbered-select';
import { SettingsLayout } from '@/components/settings-layout';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { FieldError } from '@/components/ui/field';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useVerenigingSections } from '@/lib/settings-sections';
import { useMessages, validationMessage } from '@/lang';

interface ChartAccount {
    number: string;
    name: string;
    rgs: string;
    kind: AccountKind;
}

interface RgsChoice {
    id: number;
    number: string;
    name: string;
    rgs: string;
    options: string[];
    chosen: string | null;
}

interface RgsMove {
    version: string;
    confirmed: boolean;
    choices: RgsChoice[];
}

interface Props {
    accounts: ChartAccount[];
    rgsMove: RgsMove | null;
    canEdit: boolean;
}

const SETTINGS = '/settings/rekeningschema';

// The settings section Rekeningschema: the accounts by rubriek on their RGS codes, and the move to a
// later RGS release from the next boekjaar on (docs/ARCHITECTURE.md 4.8).
export default function Rekeningschema({ accounts, rgsMove, canEdit }: Props) {
    const t = useMessages();
    const sections = useVerenigingSections();

    return (
        <SettingsLayout title={t.settings.vereniging.title} sections={sections} current={SETTINGS} wide>
            {rgsMove && <RgsNotice move={rgsMove} canEdit={canEdit} />}
            <Chart accounts={accounts} />
        </SettingsLayout>
    );
}

function RgsNotice({ move, canEdit }: { move: RgsMove; canEdit: boolean }) {
    const t = useMessages();
    const r = t.rekeningschema.rgsMove;
    const form = useForm({
        version: move.version,
        codes: Object.fromEntries(move.choices.map((choice) => [String(choice.id), choice.chosen ?? ''])),
    });
    const errors: Partial<Record<string, string>> = form.errors;
    const error = (field: string) => errors[field] && validationMessage(t, errors[field]);

    return (
        <Alert>
            <InfoIcon />
            <AlertTitle>{move.confirmed ? r.confirmed(move.version) : r.title(move.version)}</AlertTitle>
            <AlertDescription className="flex flex-col gap-4">
                <p>{move.choices.length > 0 ? r.choose : r.automatic}</p>
                {canEdit && (
                    <form
                        className="flex w-full flex-col gap-4"
                        onSubmit={(event) => {
                            event.preventDefault();
                            form.post(`${SETTINGS}/overstap`, { preserveScroll: true });
                        }}
                    >
                        {move.choices.map((choice) => (
                            <div key={choice.id} className="flex flex-col gap-1">
                                <NumberedSelect
                                    id={`rgs-${choice.id}`}
                                    name={`codes[${choice.id}]`}
                                    label={r.choiceFor(`${choice.number} ${choice.name}`, choice.rgs)}
                                    items={choice.options.map((code) => ({ value: code, number: '', name: code }))}
                                    defaultValue={choice.chosen}
                                    onValue={(value) =>
                                        form.setData('codes', { ...form.data.codes, [choice.id]: value })
                                    }
                                />
                                {error(`codes.${choice.id}`) && <FieldError>{error(`codes.${choice.id}`)}</FieldError>}
                            </div>
                        ))}
                        {error('version') && <FieldError>{error('version')}</FieldError>}
                        <Button type="submit" className="self-start" disabled={form.processing}>
                            {move.confirmed ? r.change : r.confirm}
                        </Button>
                    </form>
                )}
            </AlertDescription>
        </Alert>
    );
}

function Chart({ accounts }: { accounts: ChartAccount[] }) {
    const t = useMessages();
    const rubrieken: Partial<Record<string, string>> = t.account.rubrieken;
    const groups = [...Map.groupBy(accounts, (account) => account.number.charAt(0))];

    return (
        <div className="overflow-x-auto rounded-lg border">
            <Table>
                <TableCaption className="sr-only">{t.rekeningschema.caption}</TableCaption>
                <TableHeader className="bg-muted">
                    <TableRow>
                        <TableHead scope="col" className="w-20">
                            {t.rekeningschema.number}
                        </TableHead>
                        <TableHead scope="col">{t.common.name}</TableHead>
                        <TableHead scope="col" className="hidden md:table-cell">
                            {t.rapporten.kind}
                        </TableHead>
                        <TableHead scope="col" className="hidden sm:table-cell">
                            {t.rekeningschema.rgs}
                        </TableHead>
                    </TableRow>
                </TableHeader>
                {groups.map(([rubriek, items]) => (
                    <TableBody key={rubriek}>
                        <TableRow className="bg-muted/50">
                            <TableHead scope="colgroup" colSpan={4} className="font-semibold">
                                {rubriek} · {rubrieken[rubriek]}
                            </TableHead>
                        </TableRow>
                        {items.map((account) => (
                            <TableRow key={account.number}>
                                <TableCell className="tabular-nums">{account.number}</TableCell>
                                <TableCell className="whitespace-normal">{account.name}</TableCell>
                                <TableCell className="hidden md:table-cell">
                                    <KindBadge kind={account.kind} />
                                </TableCell>
                                <TableCell className="hidden font-mono text-xs sm:table-cell">{account.rgs}</TableCell>
                            </TableRow>
                        ))}
                    </TableBody>
                ))}
            </Table>
        </div>
    );
}
