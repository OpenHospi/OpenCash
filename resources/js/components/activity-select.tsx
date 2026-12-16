// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { PlusIcon } from 'lucide-react';
import { useState } from 'react';

import { FormDialog } from '@/components/form-dialog';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import {
    Select,
    SelectContent,
    SelectGroup,
    SelectItem,
    SelectSeparator,
    SelectTrigger,
    SelectValue,
} from '@/components/ui/select';
import { useMessages } from '@/lang';

/** The activiteiten per kostenplaats as the server sends them; null while the vereniging has them off. */
export type Activiteiten = Partial<Record<string, string[]>> | null;

const NEW = 'new';

interface Props {
    id: string;
    name: string;
    kostenplaats: string;
    activiteiten: Partial<Record<string, string[]>>;
    defaultValue?: string | null;
    labelClassName?: string;
    labelledBy?: string;
}

/**
 * Picks an activiteit of the line's kostenplaats, or none, and creates a new one in a dialog
 * (docs/ARCHITECTURE.md 4.5). The caller keys it by the kostenplaats, so another kostenplaats
 * clears the choice.
 */
export function ActivitySelect({
    id,
    name,
    kostenplaats,
    activiteiten,
    defaultValue,
    labelClassName,
    labelledBy,
}: Props) {
    const t = useMessages();
    const a = t.activiteiten;
    const [added, setAdded] = useState<string[]>([]);
    const [value, setValue] = useState(defaultValue ?? '');
    const [creating, setCreating] = useState(false);
    const [draft, setDraft] = useState('');
    const [exists, setExists] = useState(false);
    const names = [...(activiteiten[kostenplaats] ?? []), ...added];
    const items = [
        { value: '', label: a.none },
        ...names.map((activity) => ({ value: activity, label: activity })),
        { value: NEW, label: a.new },
    ];

    return (
        <Field>
            <FieldLabel htmlFor={id} className={labelClassName}>
                {a.label}
            </FieldLabel>
            <Select
                name={name}
                items={items}
                value={value}
                onValueChange={(next: string | null) => {
                    if (next === NEW) {
                        setDraft('');
                        setExists(false);
                        setCreating(true);
                    } else {
                        setValue(next ?? '');
                    }
                }}
            >
                <SelectTrigger id={id} aria-labelledby={labelledBy} className="w-full">
                    <SelectValue />
                </SelectTrigger>
                <SelectContent>
                    <SelectGroup>
                        <SelectItem value="">{a.none}</SelectItem>
                        {names.map((activity) => (
                            <SelectItem key={activity} value={activity}>
                                {activity}
                            </SelectItem>
                        ))}
                    </SelectGroup>
                    <SelectSeparator />
                    <SelectItem value={NEW}>
                        <PlusIcon />
                        {a.new}
                    </SelectItem>
                </SelectContent>
            </Select>
            <FormDialog
                open={creating}
                onOpenChange={setCreating}
                title={a.newTitle}
                line={kostenplaats}
                submit={a.add}
                onSubmit={() => {
                    const activity = draft.trim();
                    if (names.some((other) => other.toLocaleLowerCase() === activity.toLocaleLowerCase())) {
                        setExists(true);
                        return;
                    }
                    setAdded((current) => [...current, activity]);
                    setValue(activity);
                    setCreating(false);
                }}
            >
                <Field data-invalid={exists || undefined}>
                    <FieldLabel htmlFor={`${id}-new`}>{t.common.name}</FieldLabel>
                    <Input
                        id={`${id}-new`}
                        value={draft}
                        onChange={(event) => {
                            setDraft(event.target.value);
                            setExists(false);
                        }}
                        aria-invalid={exists || undefined}
                        aria-describedby={exists ? `${id}-new-error` : undefined}
                        required
                    />
                    <FieldError id={`${id}-new-error`}>{exists && a.exists}</FieldError>
                </Field>
            </FormDialog>
        </Field>
    );
}
