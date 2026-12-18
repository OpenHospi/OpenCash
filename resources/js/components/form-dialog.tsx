// SPDX-FileCopyrightText: shadcn
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import type { ReactElement, ReactNode, RefObject } from 'react';

import { Button } from '@/components/ui/button';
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
import { FieldGroup } from '@/components/ui/field';
import { useMessages } from '@/lang';

interface Props {
    /** The button that opens the dialog; without it the caller opens it through `open`. */
    trigger?: ReactElement;
    open?: boolean;
    onOpenChange?: (open: boolean) => void;
    /** Where the focus goes on close when the dialog was opened from a menu that is gone. */
    finalFocus?: RefObject<HTMLElement | null>;
    title: string;
    line?: string;
    submit: string;
    /** Turns the submit button off, such as while a request runs. */
    disabled?: boolean;
    /** Runs after the browser's own checks of the fields pass. */
    onSubmit?: () => void;
    /** The fields; a dialog that only confirms a step has none. */
    children?: ReactNode;
}

// shadcn/ui's Dialog with a form, as its docs show it: title, fields, cancel and submit.
export function FormDialog({
    trigger,
    open,
    onOpenChange,
    finalFocus,
    title,
    line,
    submit,
    disabled,
    onSubmit,
    children,
}: Props) {
    const t = useMessages();

    return (
        <Dialog open={open} onOpenChange={onOpenChange}>
            {trigger && <DialogTrigger render={trigger} />}
            {/* A long form scrolls inside the dialog, so its buttons stay reachable on a short screen. */}
            <DialogContent className="max-h-[calc(100dvh-2rem)] overflow-y-auto sm:max-w-md" finalFocus={finalFocus}>
                <form
                    onSubmit={(event) => {
                        event.preventDefault();
                        // A dialog opened from a field of another form keeps its submit to itself.
                        event.stopPropagation();
                        onSubmit?.();
                    }}
                    className="grid gap-6"
                >
                    {/* The close button sits in the top right corner, over a long title. */}
                    <DialogHeader className="pr-8">
                        <DialogTitle>{title}</DialogTitle>
                        {line && <DialogDescription>{line}</DialogDescription>}
                    </DialogHeader>
                    {children && <FieldGroup>{children}</FieldGroup>}
                    <DialogFooter>
                        <DialogClose render={<Button variant="outline" />}>{t.common.cancel}</DialogClose>
                        <Button type="submit" disabled={disabled}>
                            {submit}
                        </Button>
                    </DialogFooter>
                </form>
            </DialogContent>
        </Dialog>
    );
}
