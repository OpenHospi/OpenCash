// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import type { FormDataConvertible, FormDataKeys, FormDataType } from '@inertiajs/core';
import { Form as InertiaForm, useForm as useInertiaForm, type InertiaFormProps } from '@inertiajs/react';
import { type ComponentProps, useEffect, useRef } from 'react';

// Every form of the app goes through these two, so a field's error leaves as soon as the user
// changes that field and the others stay until the next submit (WCAG 2.2 3.3.1).

function at(data: unknown, path: string): unknown {
    return path.split('.').reduce<unknown>((value, key) => (value as Record<string, unknown> | undefined)?.[key], data);
}

function same(a: unknown, b: unknown): boolean {
    if (a === b) {
        return true;
    }
    if (typeof a !== 'object' || typeof b !== 'object' || a === null || b === null) {
        return false;
    }
    if (a instanceof Blob || b instanceof Blob) {
        return false;
    }
    const keys = Object.keys(a);
    return (
        keys.length === Object.keys(b).length &&
        keys.every((key) => same((a as Record<string, unknown>)[key], (b as Record<string, unknown>)[key]))
    );
}

/** Clears each error whose field no longer holds the value it was submitted with; returns the check. */
function useClearFixed(
    errors: Record<string, unknown>,
    processing: boolean,
    read: () => unknown,
    clear: (fields: string[]) => void,
): () => void {
    const submitted = useRef<{ data: unknown } | null>(null);
    const check = () => {
        if (processing) {
            submitted.current = null;
            return;
        }
        const fields = Object.keys(errors);
        if (fields.length === 0) {
            return;
        }
        const data = read();
        submitted.current ??= { data };
        const fixed = fields.filter((field) => !same(at(data, field), at(submitted.current?.data, field)));
        if (fixed.length > 0) {
            clear(fixed);
        }
    };
    useEffect(check);
    return check;
}

export function useForm<T extends FormDataType<T>>(data: T): InertiaFormProps<T> {
    const form = useInertiaForm<T>(data);
    useClearFixed(
        form.errors,
        form.processing,
        () => form.data,
        (fields) => form.clearErrors(...(fields as FormDataKeys<T>[])),
    );
    return form;
}

type FormProps = ComponentProps<typeof InertiaForm<Record<string, FormDataConvertible>>>;
type Slot = Parameters<Extract<FormProps['children'], (...args: never[]) => unknown>>[0];

function ClearFixed({ slot, check }: { slot: Slot; check: { current: () => void } }) {
    const run = useClearFixed(slot.errors, slot.processing, slot.getData, (fields) => slot.clearErrors(...fields));
    useEffect(() => {
        check.current = run;
    });
    return null;
}

/** Inertia's `Form`; a field the user types in reads only from the DOM, so a change runs the check. */
export function Form({ children, onChange, ...props }: FormProps) {
    const check = useRef(() => {});
    return (
        <InertiaForm
            {...props}
            onChange={(event) => {
                check.current();
                onChange?.(event);
            }}
        >
            {(slot) => (
                <>
                    <ClearFixed slot={slot} check={check} />
                    {typeof children === 'function' ? children(slot) : children}
                </>
            )}
        </InertiaForm>
    );
}
