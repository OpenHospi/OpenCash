import { cn } from 'cn';
import { Loader2Icon } from 'lucide-react';
import { useMessages } from '@/lang';

function Spinner({ className, ...props }: React.ComponentProps<'svg'>) {
    const t = useMessages();
    return (
        <Loader2Icon
            data-slot="spinner"
            role="status"
            aria-label={t.ui.loading}
            className={cn('size-4 animate-spin', className)}
            {...props}
        />
    );
}

export { Spinner };
