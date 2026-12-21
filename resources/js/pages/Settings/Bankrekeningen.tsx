// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { FolderIcon, PlusIcon } from 'lucide-react';
import { useState } from 'react';

import { BankLogo } from '@/components/bank-logo';
import { FormDialog } from '@/components/form-dialog';
import { type Numbered, NumberedSelect } from '@/components/numbered-select';
import { type PontoConsent, PontoConsentBanner } from '@/components/ponto-consent-banner';
import { RowActions, type RowDialog, rowActionsCell } from '@/components/row-actions';
import { SettingsLayout } from '@/components/settings-layout';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useVerenigingSections } from '@/lib/settings-sections';
import { useFormat, useMessages, validationMessage } from '@/lang';
import { useForm } from '@/lib/form';

interface BankAccount {
    id: number;
    name: string;
    /** The bank code of a Dutch IBAN, for the bank's logo. */
    bankCode: string | null;
    iban: string;
    ledger: string;
    kostenplaats: Numbered | null;
    statement: string | null;
    /** `linked` while Ponto reads the account, `gone` once Ponto no longer serves it. */
    ponto: 'linked' | 'gone' | null;
}

interface Props {
    accounts: BankAccount[];
    ledgerAccounts: Numbered[];
    kostenplaatsen: Numbered[];
    canEdit: boolean;
    pontoConsent: PontoConsent | null;
}

const SETTINGS = '/settings/bankrekeningen';

// The settings section Bankrekeningen: each bank account of the vereniging with the ledger account
// its lines book to and the kostenplaats that owns it (docs/ARCHITECTURE.md 4.5 and 5). Only the
// penningmeester adds one or changes its kostenplaats.
export default function Bankrekeningen({ accounts, ledgerAccounts, kostenplaatsen, canEdit, pontoConsent }: Props) {
    const t = useMessages();
    const b = t.bankrekeningen;
    const format = useFormat();
    const sections = useVerenigingSections();

    return (
        <SettingsLayout
            title={t.settings.vereniging.title}
            sections={sections}
            current={SETTINGS}
            action={
                canEdit &&
                ledgerAccounts.length > 0 && (
                    <Register ledgerAccounts={ledgerAccounts} kostenplaatsen={kostenplaatsen} />
                )
            }
        >
            <PontoConsentBanner consent={pontoConsent} />
            {accounts.length === 0 ? (
                <p className="text-sm text-muted-foreground">{b.none}</p>
            ) : (
                <div className="overflow-x-auto rounded-lg border">
                    <Table>
                        <TableCaption className="sr-only">{b.caption}</TableCaption>
                        <TableHeader className="bg-muted">
                            <TableRow>
                                <TableHead scope="col">{t.common.name}</TableHead>
                                <TableHead scope="col">{b.ledger}</TableHead>
                                <TableHead scope="col" className="hidden sm:table-cell">
                                    {b.lastStatement}
                                </TableHead>
                                {canEdit && (
                                    <TableHead scope="col" className={rowActionsCell}>
                                        <span className="sr-only">{t.common.actions}</span>
                                    </TableHead>
                                )}
                            </TableRow>
                        </TableHeader>
                        <TableBody>
                            {accounts.map((account) => (
                                <TableRow key={account.id}>
                                    <TableCell className="whitespace-normal">
                                        <div className="flex items-start gap-2">
                                            <BankLogo code={account.bankCode} />
                                            <div>
                                                <div className="flex flex-wrap items-center gap-2 font-medium">
                                                    {account.name}
                                                    {account.ponto && (
                                                        <Badge
                                                            variant={
                                                                account.ponto === 'gone' ? 'destructive' : 'secondary'
                                                            }
                                                        >
                                                            {account.ponto === 'gone'
                                                                ? t.koppelingen.ponto.deprecated
                                                                : b.viaPonto}
                                                        </Badge>
                                                    )}
                                                </div>
                                                <div className="text-muted-foreground tabular-nums">{account.iban}</div>
                                            </div>
                                        </div>
                                    </TableCell>
                                    <TableCell className="whitespace-normal">
                                        <div className="tabular-nums">{account.ledger}</div>
                                        {account.kostenplaats && (
                                            <div className="text-muted-foreground">
                                                <span className="tabular-nums">{account.kostenplaats.number}</span>{' '}
                                                {account.kostenplaats.name}
                                            </div>
                                        )}
                                    </TableCell>
                                    <TableCell className="hidden tabular-nums sm:table-cell">
                                        {account.statement ? format.date(account.statement) : ''}
                                    </TableCell>
                                    {canEdit && (
                                        <TableCell className={rowActionsCell}>
                                            <RowActions
                                                name={account.name}
                                                actions={[
                                                    {
                                                        label: b.changeKostenplaats,
                                                        icon: FolderIcon,
                                                        dialog: (dialog) => (
                                                            <KostenplaatsDialog
                                                                {...dialog}
                                                                account={account}
                                                                kostenplaatsen={kostenplaatsen}
                                                            />
                                                        ),
                                                    },
                                                ]}
                                            />
                                        </TableCell>
                                    )}
                                </TableRow>
                            ))}
                        </TableBody>
                    </Table>
                </div>
            )}
        </SettingsLayout>
    );
}

/** Registers a bank account on a bank account of the ledger, with the statement that it is the vereniging's. */
function Register({ ledgerAccounts, kostenplaatsen }: { ledgerAccounts: Numbered[]; kostenplaatsen: Numbered[] }) {
    const t = useMessages();
    const b = t.bankrekeningen;
    const [open, setOpen] = useState(false);
    const form = useForm({ account: '', iban: '', kostenplaats: '', own: false });
    const error = (field: keyof typeof form.data) => form.errors[field] && validationMessage(t, form.errors[field]);

    return (
        <FormDialog
            open={open}
            onOpenChange={(next) => {
                setOpen(next);
                if (!next) form.reset();
            }}
            trigger={
                <Button>
                    <PlusIcon data-icon="inline-start" />
                    {b.add}
                </Button>
            }
            title={b.add}
            submit={b.add}
            onSubmit={() => {
                form.transform((data) => ({ ...data, kostenplaats: data.kostenplaats || null }));
                form.post(SETTINGS, { preserveScroll: true, onSuccess: () => setOpen(false) });
            }}
        >
            <NumberedSelect
                id="bank-ledger"
                name="account"
                label={b.ledger}
                items={ledgerAccounts}
                onValue={(value) => form.setData('account', value)}
            />
            {error('account') && <FieldError>{error('account')}</FieldError>}
            <Field data-invalid={error('iban') ? true : undefined}>
                <FieldLabel htmlFor="bank-iban">{b.iban}</FieldLabel>
                <Input
                    id="bank-iban"
                    value={form.data.iban}
                    required
                    autoComplete="off"
                    className="tabular-nums"
                    aria-invalid={error('iban') ? true : undefined}
                    onChange={(event) => form.setData('iban', event.currentTarget.value)}
                />
                <FieldError>{error('iban')}</FieldError>
            </Field>
            <NumberedSelect
                id="bank-kostenplaats"
                name="kostenplaats"
                label={b.kostenplaats}
                items={kostenplaatsen}
                optional
                onValue={(value) => form.setData('kostenplaats', value)}
            />
            {error('kostenplaats') && <FieldError>{error('kostenplaats')}</FieldError>}
            <Field orientation="horizontal" data-invalid={error('own') ? true : undefined}>
                <Checkbox
                    id="bank-own"
                    checked={form.data.own}
                    required
                    onCheckedChange={(checked) => form.setData('own', checked === true)}
                />
                <FieldLabel htmlFor="bank-own" className="font-normal">
                    {b.own}
                </FieldLabel>
            </Field>
            {error('own') && <FieldError>{error('own')}</FieldError>}
        </FormDialog>
    );
}

/** Moves a bank account to another kostenplaats, or to none. */
function KostenplaatsDialog({
    account,
    kostenplaatsen,
    ...dialog
}: RowDialog & { account: BankAccount; kostenplaatsen: Numbered[] }) {
    const t = useMessages();
    const b = t.bankrekeningen;
    const current = account.kostenplaats;
    const items =
        current && !kostenplaatsen.some((item) => item.value === current.value)
            ? [...kostenplaatsen, current]
            : kostenplaatsen;
    const form = useForm({ kostenplaats: current?.value ?? '' });
    const error = form.errors.kostenplaats && validationMessage(t, form.errors.kostenplaats);

    return (
        <FormDialog
            {...dialog}
            title={b.kostenplaatsOf(account.name)}
            submit={t.common.save}
            onSubmit={() => {
                form.transform((data) => ({ kostenplaats: data.kostenplaats || null }));
                form.put(`${SETTINGS}/${account.id}`, {
                    preserveScroll: true,
                    onSuccess: () => dialog.onOpenChange(false),
                });
            }}
        >
            <NumberedSelect
                id={`bank-kostenplaats-${account.id}`}
                name="kostenplaats"
                label={b.kostenplaats}
                items={items}
                defaultValue={current?.value}
                optional
                onValue={(value) => form.setData('kostenplaats', value)}
            />
            {error && <FieldError>{error}</FieldError>}
        </FormDialog>
    );
}
