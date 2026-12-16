// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { Link } from '@inertiajs/react';
import { MoreHorizontalIcon, type LucideIcon } from 'lucide-react';
import { Fragment, type ReactNode, type RefObject, useRef, useState } from 'react';

import { Button } from '@/components/ui/button';
import {
    DropdownMenu,
    DropdownMenuCheckboxItem,
    DropdownMenuContent,
    DropdownMenuItem,
    DropdownMenuSeparator,
    DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { useMessages } from '@/lang';

/** The table cell of a row's ⋯ button: on a phone it stays at the right edge while the table scrolls. */
export const rowActionsCell = 'w-12 max-sm:sticky max-sm:right-0 max-sm:bg-background';

/** What a row action's dialog gets: its open state and where the focus returns on close. */
export interface RowDialog {
    open: boolean;
    onOpenChange: (open: boolean) => void;
    finalFocus: RefObject<HTMLElement | null>;
}

/**
 * One action of a row: a link, a dialog, a command or a switch; `destructive` ones go last.
 */
export type RowAction = {
    label: string;
    icon?: LucideIcon;
    destructive?: boolean;
    disabled?: boolean;
    /** Why the action is off, read with it. */
    hint?: string;
} & (
    | { href: string }
    | { dialog: (props: RowDialog) => ReactNode }
    | { onSelect: () => void }
    | { checked: boolean; onCheckedChange: (checked: boolean) => void }
);

/**
 * The actions of one table or list row behind a single ⋯ button, as shadcn's data-table does: the
 * destructive ones last after a separator, with the destructive item variant.
 */
export function RowActions({ name, actions }: { name: string; actions: RowAction[] }) {
    const t = useMessages();
    const trigger = useRef<HTMLButtonElement>(null);
    const [opened, setOpened] = useState<string | null>(null);
    const plain = actions.filter((action) => !action.destructive);
    const destructive = actions.filter((action) => action.destructive);

    const item = (action: RowAction) => {
        const Icon = action.icon;
        if ('checked' in action) {
            return (
                <DropdownMenuCheckboxItem
                    key={action.label}
                    checked={action.checked}
                    onCheckedChange={action.onCheckedChange}
                    disabled={action.disabled}
                >
                    {action.label}
                </DropdownMenuCheckboxItem>
            );
        }
        const common = {
            variant: action.destructive ? ('destructive' as const) : ('default' as const),
            disabled: action.disabled,
        };
        const content = (
            <>
                {Icon && <Icon />}
                {action.hint ? (
                    <span className="flex flex-col">
                        {action.label}
                        <span className="text-xs">{action.hint}</span>
                    </span>
                ) : (
                    action.label
                )}
            </>
        );
        if ('href' in action) {
            return (
                <DropdownMenuItem key={action.label} {...common} render={<Link href={action.href} />}>
                    {content}
                </DropdownMenuItem>
            );
        }
        const onClick = 'dialog' in action ? () => setOpened(action.label) : action.onSelect;
        return (
            <DropdownMenuItem key={action.label} {...common} onClick={onClick}>
                {content}
            </DropdownMenuItem>
        );
    };

    return (
        <>
            <DropdownMenu>
                <DropdownMenuTrigger
                    render={<Button ref={trigger} variant="ghost" size="icon" aria-label={t.common.actionsFor(name)} />}
                >
                    <MoreHorizontalIcon />
                </DropdownMenuTrigger>
                <DropdownMenuContent align="end" className="w-56">
                    {plain.map(item)}
                    {destructive.length > 0 && plain.length > 0 && <DropdownMenuSeparator />}
                    {destructive.map(item)}
                </DropdownMenuContent>
            </DropdownMenu>
            {actions.map((action) =>
                'dialog' in action ? (
                    <Fragment key={action.label}>
                        {action.dialog({
                            open: opened === action.label,
                            onOpenChange: (open) => setOpened(open ? action.label : null),
                            finalFocus: trigger,
                        })}
                    </Fragment>
                ) : null,
            )}
        </>
    );
}
