// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { CheckIcon, XIcon } from 'lucide-react';
import { type FormEvent, type KeyboardEvent, useEffect, useRef, useState } from 'react';

import { type Account, AccountSearch } from '@/components/AccountSearch';
import { AmountInput } from '@/components/AmountInput';
import { type Budgets, BudgetNote } from '@/components/budget-note';
import { type Numbered, NumberedSelect } from '@/components/numbered-select';
import { type Subkostenplaatsen, SubkostenplaatsSelect } from '@/components/subkostenplaats-select';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Field, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { RadioGroup, RadioGroupItem } from '@/components/ui/radio-group';
import { Textarea } from '@/components/ui/textarea';
import { useMessages, validationMessage } from '@/lang';
import { useForm } from '@/lib/form';
import { btwIn } from '@/money';

export type Kind = 'aankoop' | 'eigen_kosten';

/** The step of a review: the decision alone, or the decision with its fields open below it. */
export type Step = 'decide' | 'approve' | 'reject';

/** What every review chooses from. */
export interface Choices {
    accounts: Account[];
    kostenplaatsen: Numbered[];
    subkostenplaatsen: Subkostenplaatsen | null;
    vereniging: string;
}

/** What the review of one declaratie needs on the date of its expense. */
export interface Assessment {
    /** The vereniging is btw-plichtig on the date of the expense. */
    btw: boolean;
    /** The percent of each tariff on the date of the expense, which the deductible btw is proposed from. */
    tarieven: { hoog: number | null; laag: number | null };
    /** The room of each kostenplaats in the budget of the boekjaar of the expense. */
    budgets: Budgets;
    /** The amount is at most € 100, where a simplified invoice will do. */
    simplified: boolean;
    /** The choices of the member's last approved declaratie. */
    proposal: {
        kind: Kind | null;
        account: string;
        kostenplaats: string | null;
        subkostenplaats: string | null;
    } | null;
}

const DECLARATIES = '/declaraties';

/** The id of the open form of a review, which a keyboard shortcut submits. */
export const reviewForm = (id: number) => `review-${id}`;

/** Ctrl or Cmd with Enter submits the form from inside any of its fields. */
function submitOnModEnter(event: KeyboardEvent<HTMLFormElement>) {
    if (event.key === 'Enter' && (event.metaKey || event.ctrlKey)) {
        event.preventDefault();
        event.currentTarget.requestSubmit();
    }
}

/**
 * Reviews one waiting declaratie: Goedkeuren and Afwijzen first, then the booking fields or the
 * reason open below them. `onDone` runs once the server took the decision. The caller keys it by
 * the declaratie, and may hold the step itself.
 */
export function DeclaratieReview({
    id,
    total,
    choices,
    assessment,
    step: held,
    onStep,
    onDone,
}: {
    id: number;
    total: number;
    choices: Choices;
    assessment: Assessment;
    step?: Step;
    onStep?: (step: Step) => void;
    onDone?: () => void;
}) {
    const [own, setOwn] = useState<Step>('decide');
    const step = held ?? own;
    const setStep = onStep ?? setOwn;
    const d = useMessages().declaraties;
    const proposed = choices.kostenplaatsen.some((place) => place.value === assessment.proposal?.kostenplaats)
        ? (assessment.proposal?.kostenplaats ?? '')
        : '';

    return (
        <div className="flex flex-col gap-4">
            {step === 'decide' && (
                <BudgetNote
                    budgets={assessment.budgets}
                    kostenplaatsen={choices.kostenplaatsen}
                    added={[{ kostenplaats: proposed, cents: total }]}
                />
            )}
            <div className="flex flex-wrap gap-2">
                <Button
                    variant={step === 'reject' ? 'outline' : 'default'}
                    aria-pressed={step === 'approve'}
                    aria-keyshortcuts={onStep ? 'G' : undefined}
                    onClick={() => setStep(step === 'approve' ? 'decide' : 'approve')}
                >
                    <CheckIcon data-icon="inline-start" />
                    {d.approve}
                </Button>
                <Button
                    variant={step === 'reject' ? 'destructive' : 'outline'}
                    aria-pressed={step === 'reject'}
                    aria-keyshortcuts={onStep ? 'A' : undefined}
                    onClick={() => setStep(step === 'reject' ? 'decide' : 'reject')}
                >
                    <XIcon data-icon="inline-start" />
                    {d.reject}
                </Button>
            </div>
            {step === 'approve' && (
                <Approve
                    id={id}
                    total={total}
                    choices={choices}
                    assessment={assessment}
                    onBack={() => setStep('decide')}
                    onDone={onDone}
                />
            )}
            {step === 'reject' && <Reject id={id} onBack={() => setStep('decide')} onDone={onDone} />}
        </div>
    );
}

/** The booking fields of Goedkeuren, filled in from the member's last approved declaratie. */
function Approve({
    id,
    total,
    choices,
    assessment,
    onBack,
    onDone,
}: {
    id: number;
    total: number;
    choices: Choices;
    assessment: Assessment;
    onBack: () => void;
    onDone?: () => void;
}) {
    const t = useMessages();
    const d = t.declaraties;
    const { proposal } = assessment;
    const account = choices.accounts.find((option) => option.number === proposal?.account);
    const kostenplaats = choices.kostenplaatsen.some((place) => place.value === proposal?.kostenplaats)
        ? (proposal?.kostenplaats ?? '')
        : '';
    const subkostenplaats =
        kostenplaats &&
        choices.subkostenplaatsen?.[kostenplaats]?.some((sub) => sub.value === proposal?.subkostenplaats)
            ? (proposal?.subkostenplaats ?? '')
            : '';
    const form = useForm({
        account: account ? String(account.value) : '',
        kind: proposal?.kind ?? ('aankoop' as Kind),
        kostenplaats,
        subkostenplaats,
        btw: '',
        btw_cents: null as number | null,
        invoice: false,
        reason: '',
    });
    const errors: Partial<Record<string, string>> = form.errors;
    const error = (field: string) => {
        const key = errors[field] ?? errors[`lines.0.${field}`];
        return key && validationMessage(t, key);
    };
    // Only btw deducted on an invoice leaves the cost; the server books the same split.
    const tariff = form.data.btw === 'hoog' || form.data.btw === 'laag' ? assessment.tarieven[form.data.btw] : null;
    const deducted = form.data.invoice && tariff !== null ? (form.data.btw_cents ?? btwIn(total, tariff)) : 0;

    const submit = (event: FormEvent) => {
        event.preventDefault();
        form.transform((data) => ({
            ...data,
            kostenplaats: data.kostenplaats || null,
            subkostenplaats: data.subkostenplaats || null,
            btw: data.btw || null,
            btw_cents: data.btw ? data.btw_cents : null,
            reason: data.reason || null,
        }));
        form.post(`${DECLARATIES}/${id}/goedkeuring`, { preserveScroll: true, onSuccess: onDone });
    };

    return (
        <form
            id={reviewForm(id)}
            onSubmit={submit}
            onKeyDown={submitOnModEnter}
            aria-label={d.approveTitle}
            className="border-t pt-4"
        >
            <FieldGroup>
                <Field>
                    <FieldLabel id={`approve-kind-${id}`}>{d.kind}</FieldLabel>
                    <RadioGroup
                        aria-labelledby={`approve-kind-${id}`}
                        value={form.data.kind}
                        onValueChange={(value) =>
                            form.setData('kind', value === 'eigen_kosten' ? 'eigen_kosten' : 'aankoop')
                        }
                    >
                        {(['aankoop', 'eigen_kosten'] as const).map((kind) => (
                            <Field key={kind} orientation="horizontal">
                                <RadioGroupItem value={kind} id={`approve-kind-${id}-${kind}`} />
                                <FieldLabel htmlFor={`approve-kind-${id}-${kind}`} className="font-normal">
                                    {d.kinds[kind]}
                                </FieldLabel>
                            </Field>
                        ))}
                    </RadioGroup>
                </Field>
                <AccountSearch
                    name="account"
                    label={t.newBooking.account}
                    accounts={choices.accounts}
                    defaultNumber={account?.number}
                    error={error('account') || error('date') || undefined}
                    onAccount={(chosen) => form.setData('account', chosen ? String(chosen.value) : '')}
                />
                <NumberedSelect
                    id={`approve-kostenplaats-${id}`}
                    name="kostenplaats"
                    label={t.common.kostenplaats}
                    items={choices.kostenplaatsen}
                    defaultValue={kostenplaats || null}
                    optional
                    onValue={(value) => form.setData((data) => ({ ...data, kostenplaats: value, subkostenplaats: '' }))}
                />
                {error('kostenplaats') && <FieldError>{error('kostenplaats')}</FieldError>}
                {choices.subkostenplaatsen && form.data.kostenplaats && (
                    <SubkostenplaatsSelect
                        key={form.data.kostenplaats}
                        id={`approve-subkostenplaats-${id}`}
                        name="subkostenplaats"
                        kostenplaats={form.data.kostenplaats}
                        subkostenplaatsen={choices.subkostenplaatsen}
                        defaultValue={form.data.subkostenplaats || null}
                        onValue={(value) => form.setData('subkostenplaats', value)}
                    />
                )}
                {assessment.btw && (
                    <>
                        <Field data-invalid={error('btw') ? true : undefined}>
                            <FieldLabel htmlFor={`approve-btw-${id}`}>{d.btwTariff}</FieldLabel>
                            <NativeSelect
                                id={`approve-btw-${id}`}
                                value={form.data.btw}
                                onChange={(event) => form.setData('btw', event.currentTarget.value)}
                            >
                                <NativeSelectOption value="">{t.newBooking.btwCodes.geen}</NativeSelectOption>
                                <NativeSelectOption value="hoog">{t.newBooking.btwCodes.hoog}</NativeSelectOption>
                                <NativeSelectOption value="laag">{t.newBooking.btwCodes.laag}</NativeSelectOption>
                            </NativeSelect>
                            <FieldError>{error('btw')}</FieldError>
                        </Field>
                        {form.data.btw && (
                            <>
                                <AmountInput
                                    key={form.data.btw}
                                    label={t.newBooking.btwAmount}
                                    required={false}
                                    defaultCents={tariff !== null ? btwIn(total, tariff) : undefined}
                                    error={error('btw_cents')}
                                    onCents={(cents) => form.setData('btw_cents', cents)}
                                />
                                <Field orientation="horizontal">
                                    <Checkbox
                                        id={`approve-invoice-${id}`}
                                        checked={form.data.invoice}
                                        onCheckedChange={(checked) => form.setData('invoice', checked === true)}
                                    />
                                    <FieldLabel htmlFor={`approve-invoice-${id}`} className="font-normal">
                                        {d.invoice}
                                    </FieldLabel>
                                </Field>
                                <Alert>
                                    <AlertDescription>
                                        {assessment.simplified ? d.simplified : d.fullInvoice(choices.vereniging)}{' '}
                                        {d.btwAsCost}
                                    </AlertDescription>
                                </Alert>
                                {errors.reason && (
                                    <Field data-invalid>
                                        <FieldLabel htmlFor={`approve-reason-${id}`}>
                                            {t.newBooking.btwReason}
                                        </FieldLabel>
                                        <Textarea
                                            id={`approve-reason-${id}`}
                                            maxLength={500}
                                            value={form.data.reason}
                                            aria-invalid
                                            onChange={(event) => form.setData('reason', event.currentTarget.value)}
                                        />
                                        <FieldError>{error('reason')}</FieldError>
                                    </Field>
                                )}
                            </>
                        )}
                    </>
                )}
                <BudgetNote
                    budgets={assessment.budgets}
                    kostenplaatsen={choices.kostenplaatsen}
                    added={[{ kostenplaats: form.data.kostenplaats, cents: total - deducted }]}
                />
                <div className="flex flex-wrap gap-2">
                    <Button type="submit" disabled={form.processing}>
                        {d.book}
                    </Button>
                    <Button type="button" variant="ghost" onClick={onBack}>
                        {t.common.back}
                    </Button>
                </div>
            </FieldGroup>
        </form>
    );
}

/** The reason of Afwijzen, which the member gets by e-mail. */
function Reject({ id, onBack, onDone }: { id: number; onBack: () => void; onDone?: () => void }) {
    const t = useMessages();
    const d = t.declaraties;
    const form = useForm({ reason: '' });
    const message = form.errors.reason && validationMessage(t, form.errors.reason);
    const field = useRef<HTMLTextAreaElement>(null);
    // The reason is all this step asks, so the cursor goes there.
    useEffect(() => field.current?.focus(), []);

    return (
        <form
            id={reviewForm(id)}
            aria-label={d.rejectTitle}
            onKeyDown={submitOnModEnter}
            className="border-t pt-4"
            onSubmit={(event) => {
                event.preventDefault();
                form.post(`${DECLARATIES}/${id}/afwijzing`, { preserveScroll: true, onSuccess: onDone });
            }}
        >
            <FieldGroup>
                <Field data-invalid={message ? true : undefined}>
                    <FieldLabel htmlFor={`reject-reason-${id}`}>{d.reason}</FieldLabel>
                    <Textarea
                        ref={field}
                        id={`reject-reason-${id}`}
                        required
                        maxLength={500}
                        value={form.data.reason}
                        aria-invalid={message ? true : undefined}
                        onChange={(event) => form.setData('reason', event.currentTarget.value)}
                    />
                    <FieldError>{message}</FieldError>
                </Field>
                <div className="flex flex-wrap gap-2">
                    <Button type="submit" variant="destructive" disabled={form.processing}>
                        {d.rejectConfirm}
                    </Button>
                    <Button type="button" variant="ghost" onClick={onBack}>
                        {t.common.cancel}
                    </Button>
                </div>
            </FieldGroup>
        </form>
    );
}
