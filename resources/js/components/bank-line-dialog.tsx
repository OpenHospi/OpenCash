// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { TriangleAlertIcon } from 'lucide-react';
import { useState } from 'react';

import { type Account, AccountSearch } from '@/components/AccountSearch';
import { AmountInput } from '@/components/AmountInput';
import { AssetLine, type AssetSettings, assetState } from '@/components/asset-line';
import { SimpleSelect } from '@/components/booking-lines';
import { FormDialog } from '@/components/form-dialog';
import { type Numbered, NumberedSelect } from '@/components/numbered-select';
import type { RowDialog } from '@/components/row-actions';
import { SubkostenplaatsSelect, type Subkostenplaatsen } from '@/components/subkostenplaats-select';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Textarea } from '@/components/ui/textarea';
import { useFormat, useMessages, validationMessage } from '@/lang';
import { btwIn } from '@/money';
import { useForm } from '@/lib/form';

/** A bank line that waits in Te verwerken, as the server describes it. */
export interface BankLine {
    id: number;
    account: string | null;
    date: string;
    counterparty: string | null;
    iban: string | null;
    description: string;
    code: string | null;
    cents: number;
    /** The booking of the last line from the same counterparty. */
    proposal: {
        account: number;
        kostenplaats: number | null;
        subkostenplaats: number | null;
        /** The approved declaratie the line repays, which booking it closes. */
        declaratie?: number;
        /** The relatie whose open item the line books: the declaratie's member, or the relatie of the IBAN. */
        relatie?: number | null;
        /** The number of the Mollie invoice the line pays, whose btw is deducted already. */
        mollieInvoice?: string;
    } | null;
    /** The due recurring booking the line pays: same bank account, amount and IBAN, within a week of its date. */
    recurring: { id: number; description: string | null; due: string } | null;
    /** The Congressus invoices the line collects or returns, and what it differs from their sum. */
    congressus: {
        storno: boolean;
        invoices: { number: string; cents: number }[];
        difference: number;
    } | null;
    /** The percent of each btw tariff on the line's date, or null while the vereniging is not btw-plichtig then. */
    tarieven: { hoog: number | null; laag: number | null } | null;
    /** Whether the line waits for the decision whether it repeats a line read before. */
    possibleDuplicate: boolean;
}

type BtwCode = 'geen' | 'hoog' | 'laag';

/** The choice that adds the line's counterparty as a new relatie. */
const NEW = 'new';

/** An account a bank line may book against; `parked` marks Nog te verwerken, `openItems` an account whose lines name a relatie. */
export type LedgerAccount = Account & { parked: boolean; openItems?: boolean };

/** What a bank line may book against. */
export interface BankChoices {
    ledgerAccounts: LedgerAccount[];
    kostenplaatsen: Numbered[];
    subkostenplaatsen: Subkostenplaatsen;
    /** The relaties by name; the value is the id. */
    relaties: Numbered[];
    /** The activeringsgrens and afschrijvingstermijn, for a line on an asset account. */
    assetSettings: AssetSettings;
}

type Props = RowDialog &
    BankChoices & {
        title: string;
        submit: string;
        /** The line the form starts with. */
        line: BankLine;
        /** The lines the penningmeester may pick instead, such as for a document still to link. */
        lines?: BankLine[];
        /** The document still to link that the entry gets. */
        document?: number;
    };

/** Names a bank line the way a statement shows it: who, the date and the amount. */
export function useBankLineLabel() {
    const t = useMessages();
    const format = useFormat();
    return (line: BankLine) =>
        `${line.counterparty ?? line.iban ?? t.teVerwerken.unknownCounterparty} · ${format.date(line.date)} · ${format.money(line.cents)}`;
}

/**
 * Books a bank line against the bank: the proposal filled in, which the penningmeester confirms or
 * changes (docs/ARCHITECTURE.md 6). With `lines` the penningmeester may pick another line.
 */
export function BankLineDialog({ title, submit, line: start, lines, document, ...rest }: Props) {
    const t = useMessages();
    const label = useBankLineLabel();
    const [line, setLine] = useState(start);
    const items = (lines ?? []).map((item) => ({ value: String(item.id), number: '', name: label(item) }));

    return (
        <Form key={line.id} title={title} submit={submit} line={line} document={document} {...rest}>
            {lines && lines.length > 1 && (
                <NumberedSelect
                    id={`bank-line-${document ?? line.id}`}
                    name="line"
                    label={t.teVerwerken.line}
                    items={items}
                    defaultValue={String(line.id)}
                    onValue={(value) => setLine(lines.find((item) => String(item.id) === value) ?? start)}
                />
            )}
        </Form>
    );
}

type FormProps = Omit<Props, 'lines'> & { children: React.ReactNode };

function Form({
    title,
    submit,
    line,
    document,
    ledgerAccounts,
    kostenplaatsen,
    subkostenplaatsen,
    relaties,
    assetSettings,
    children,
    ...dialog
}: FormProps) {
    const t = useMessages();
    const v = t.teVerwerken;
    const format = useFormat();
    const proposal = line.proposal;
    const form = useForm({
        account: proposal ? String(proposal.account) : '',
        kostenplaats: proposal?.kostenplaats ? String(proposal.kostenplaats) : '',
        subkostenplaats: proposal?.subkostenplaats ? String(proposal.subkostenplaats) : '',
        relatie: proposal?.relatie ? String(proposal.relatie) : '',
        description: [line.counterparty, line.description].filter(Boolean).join(' ').slice(0, 500),
        reason: '',
    });
    const chosen = ledgerAccounts.find((account) => String(account.value) === form.data.account);
    const errors: Partial<Record<string, string>> = form.errors;
    const error = (field: string) => {
        const key = errors[field] ?? errors[`lines.0.${field}`];
        return key && validationMessage(t, key);
    };
    const result = chosen?.kind === 'baten' || chosen?.kind === 'lasten';
    // Money out on an asset account buys a fixed asset, which takes the kostenplaats and the btw.
    const buys = chosen?.asset === true && line.cents < 0;
    const [asset, setAsset] = useState<{ name: string | null; life: string }>({
        name: null,
        life: assetSettings.afschrijvingstermijn === null ? '' : String(assetSettings.afschrijvingstermijn),
    });
    const [version, setVersion] = useState(0);
    const n = t.newBooking;
    const [btw, setBtw] = useState<{ code: BtwCode; cents: number | null; typed: boolean; version: number }>({
        code: 'geen',
        cents: null,
        typed: false,
        version: 0,
    });
    const tarieven = line.tarieven;
    // Money in on a cost is a credit note and money out on an income a refund; both lower the btw.
    const taxable = tarieven !== null && (result || buys);
    const btwItems = (['geen', 'hoog', 'laag'] as const)
        .filter((code) => code === 'geen' || tarieven?.[code] != null)
        .map((code) => ({ value: code, label: n.btwCodes[code] }));
    const percent = taxable && btw.code !== 'geen' ? (tarieven?.[btw.code] ?? null) : null;
    const proposed = percent === null ? null : btwIn(Math.abs(line.cents), percent);
    // NOTE: no specification governs this: our own design. The warning only guides the form; the
    // server compares the typed amount with its own and asks for the reason again.
    const differs = btw.typed && btw.cents !== null && proposed !== null && Math.abs(btw.cents - proposed) > 1;
    const mollieInvoice = percent !== null ? proposal?.mollieInvoice : undefined;
    const asksReason = differs || mollieInvoice !== undefined;
    const net = Math.abs(line.cents) - (percent === null ? 0 : ((btw.typed ? btw.cents : proposed) ?? 0));
    const makes = line.cents < 0 && assetState(chosen, net, assetSettings.activeringsgrens) === 'make';

    return (
        <FormDialog
            {...dialog}
            title={title}
            line={`${format.date(line.date)} · ${format.money(line.cents)}`}
            submit={submit}
            onSubmit={() => {
                form.transform((data) => ({
                    ...data,
                    account: data.account || null,
                    kostenplaats: data.kostenplaats || null,
                    subkostenplaats: data.subkostenplaats || null,
                    relatie: chosen?.openItems && data.relatie && data.relatie !== NEW ? data.relatie : null,
                    new_relatie: chosen?.openItems === true && data.relatie === NEW,
                    document: document ?? null,
                    declaratie:
                        proposal?.declaratie !== undefined && String(proposal.account) === data.account
                            ? proposal.declaratie
                            : null,
                    btw: percent === null ? null : btw.code,
                    btw_cents: percent !== null && btw.typed ? btw.cents : null,
                    reason: asksReason ? data.reason : null,
                    asset: makes ? { name: asset.name ?? data.description, life: Number(asset.life) } : null,
                }));
                form.post(`/te-verwerken/${line.id}/boeking`, {
                    preserveScroll: true,
                    onSuccess: () => dialog.onOpenChange(false),
                });
            }}
        >
            {children}
            <AccountSearch
                key={version}
                name="account"
                label={v.account}
                accounts={ledgerAccounts}
                defaultNumber={chosen?.number}
                error={error('account') || error('date') || error('document') || error('declaratie') || undefined}
                onAccount={(account) => form.setData('account', account ? String(account.value) : '')}
            />
            {chosen?.openItems && (
                <NumberedSelect
                    key={chosen.value}
                    id={`relatie-${line.id}`}
                    name="relatie"
                    label={n.relatie}
                    items={
                        line.counterparty
                            ? [...relaties, { value: NEW, number: '', name: v.newRelatie(line.counterparty) }]
                            : relaties
                    }
                    defaultValue={form.data.relatie}
                    optional
                    placeholder={n.relatieNone}
                    onValue={(relatie) => form.setData('relatie', relatie)}
                />
            )}
            {chosen?.openItems && error('relatie') && <FieldError>{error('relatie')}</FieldError>}
            {chosen?.parked && (
                <Alert>
                    <TriangleAlertIcon />
                    <AlertDescription>{v.parkedWarning}</AlertDescription>
                </Alert>
            )}
            {(result || buys) && (
                <>
                    <NumberedSelect
                        key={buys ? 'asset' : 'result'}
                        id={`kostenplaats-${line.id}`}
                        name="kostenplaats"
                        label={t.common.kostenplaats}
                        items={kostenplaatsen}
                        defaultValue={form.data.kostenplaats}
                        optional={!buys}
                        onValue={(value) =>
                            form.setData((data) => ({ ...data, kostenplaats: value, subkostenplaats: '' }))
                        }
                    />
                    {error('kostenplaats') && <FieldError>{error('kostenplaats')}</FieldError>}
                    {result && subkostenplaatsen && form.data.kostenplaats && (
                        <SubkostenplaatsSelect
                            key={form.data.kostenplaats}
                            id={`subkostenplaats-${line.id}`}
                            name="subkostenplaats"
                            kostenplaats={form.data.kostenplaats}
                            subkostenplaatsen={subkostenplaatsen}
                            defaultValue={form.data.subkostenplaats}
                            onValue={(value) => form.setData('subkostenplaats', value)}
                        />
                    )}
                </>
            )}
            {taxable && (
                <div className="grid grid-cols-2 gap-3">
                    <SimpleSelect
                        id={`btw-${line.id}`}
                        label={n.btw}
                        items={btwItems}
                        defaultValue={btw.code}
                        error={error('btw')}
                        onValue={(code) =>
                            setBtw((current) => ({
                                code: code as BtwCode,
                                cents: null,
                                typed: false,
                                version: current.version + 1,
                            }))
                        }
                    />
                    {proposed !== null && (
                        <AmountInput
                            key={btw.version}
                            label={n.btwAmount}
                            defaultCents={proposed}
                            required={false}
                            error={error('btw_cents')}
                            onCents={(cents) => setBtw((current) => ({ ...current, cents, typed: true }))}
                        />
                    )}
                </div>
            )}
            {line.cents < 0 && (
                <AssetLine
                    id={`bank-${line.id}`}
                    account={chosen}
                    cents={net}
                    settings={assetSettings}
                    accounts={ledgerAccounts}
                    asset={{ name: asset.name ?? form.data.description, life: asset.life }}
                    onAsset={setAsset}
                    onSwitch={(account) => {
                        form.setData('account', String(account.value));
                        setVersion((current) => current + 1);
                    }}
                    errors={{ name: error('asset.name'), life: error('asset.life') }}
                />
            )}
            {differs && (
                <Alert>
                    <TriangleAlertIcon />
                    <AlertTitle>{n.btwDiffers}</AlertTitle>
                    <AlertDescription className="tabular-nums">
                        {format.money(Math.abs((btw.cents ?? 0) - (proposed ?? 0)))}
                    </AlertDescription>
                </Alert>
            )}
            {mollieInvoice !== undefined && (
                <Alert>
                    <TriangleAlertIcon />
                    <AlertDescription>{v.mollieInvoiceBtw(mollieInvoice)}</AlertDescription>
                </Alert>
            )}
            {(asksReason || errors.reason !== undefined) && (
                <Field data-invalid={error('reason') ? true : undefined}>
                    <FieldLabel htmlFor={`reason-${line.id}`}>
                        {mollieInvoice !== undefined ? v.mollieInvoiceReason : n.btwReason}
                    </FieldLabel>
                    <Textarea
                        id={`reason-${line.id}`}
                        value={form.data.reason}
                        maxLength={500}
                        required
                        aria-invalid={error('reason') ? true : undefined}
                        onChange={(event) => form.setData('reason', event.currentTarget.value)}
                    />
                    <FieldError>{error('reason')}</FieldError>
                </Field>
            )}
            <Field data-invalid={error('description') ? true : undefined}>
                <FieldLabel htmlFor={`description-${line.id}`}>{t.common.description}</FieldLabel>
                <Input
                    id={`description-${line.id}`}
                    value={form.data.description}
                    maxLength={500}
                    required
                    onChange={(event) => form.setData('description', event.currentTarget.value)}
                />
                <FieldError>{error('description')}</FieldError>
            </Field>
        </FormDialog>
    );
}
