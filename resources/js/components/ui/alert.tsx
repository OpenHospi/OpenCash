import * as React from 'react';
import { cva, type VariantProps } from 'class-variance-authority';
import { cn } from 'cn';

const alertVariants = cva(
    "group/alert relative grid w-full gap-0.5 rounded-lg border px-4 py-3 text-left text-sm has-[>svg]:grid-cols-[auto_1fr] sm:has-data-[slot=alert-action]:grid-cols-[1fr_auto] sm:has-data-[slot=alert-action]:has-[>svg]:grid-cols-[auto_1fr_auto] has-[>svg]:gap-x-2.5 *:[svg]:row-span-2 *:[svg]:translate-y-0.5 *:[svg]:text-current *:[svg:not([class*='size-'])]:size-4",
    {
        variants: {
            variant: {
                default: 'bg-card text-card-foreground',
                // Asks the reader to act: the tint of a checked option card, from the primary only.
                attention: 'border-primary/30 bg-primary/5 text-card-foreground *:[svg]:text-primary',
                destructive:
                    'bg-card text-destructive *:data-[slot=alert-description]:text-destructive *:[svg]:text-current',
            },
        },
        defaultVariants: {
            variant: 'default',
        },
    },
);

// Without a title, a wide alert keeps one row, so its icon, text and action share a centre line.
const untitledAction =
    'sm:has-data-[slot=alert-action]:[&:not(:has(>[data-slot=alert-title]))]:items-center sm:has-data-[slot=alert-action]:[&:not(:has(>[data-slot=alert-title]))>*]:row-span-1 sm:has-data-[slot=alert-action]:[&:not(:has(>[data-slot=alert-title]))>svg]:translate-y-0';

function Alert({ className, variant, ...props }: React.ComponentProps<'div'> & VariantProps<typeof alertVariants>) {
    return (
        <div
            data-slot="alert"
            role="alert"
            className={cn(alertVariants({ variant }), untitledAction, className)}
            {...props}
        />
    );
}

function AlertTitle({ className, ...props }: React.ComponentProps<'div'>) {
    return (
        <div
            data-slot="alert-title"
            className={cn(
                'font-medium group-has-[>svg]/alert:col-start-2 [&_a]:underline [&_a]:underline-offset-3 [&_a]:hover:text-foreground',
                className,
            )}
            {...props}
        />
    );
}

function AlertDescription({ className, ...props }: React.ComponentProps<'div'>) {
    return (
        <div
            data-slot="alert-description"
            className={cn(
                'text-sm text-pretty text-muted-foreground [&_a]:underline [&_a]:underline-offset-3 [&_a]:hover:text-foreground [&_p:not(:last-child)]:mb-4',
                className,
            )}
            {...props}
        />
    );
}

function AlertAction({ className, ...props }: React.ComponentProps<'div'>) {
    // Beside the text on a wide screen, centred on its height; below it on a phone.
    return (
        <div
            data-slot="alert-action"
            className={cn(
                'mt-2 max-sm:group-has-[>svg]/alert:col-start-2 sm:col-[-2/-1] sm:row-[1/span_2] sm:mt-0 sm:ml-2 sm:self-center',
                className,
            )}
            {...props}
        />
    );
}

export { Alert, AlertTitle, AlertDescription, AlertAction };
