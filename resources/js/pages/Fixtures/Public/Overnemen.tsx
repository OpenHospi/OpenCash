// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { useState } from 'react';

import { AuthFrame } from '@/components/auth-frame';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardFooter, CardHeader } from '@/components/ui/card';
import { Field, FieldLabel } from '@/components/ui/field';
import { RadioGroup, RadioGroupItem } from '@/components/ui/radio-group';
import { useMessages } from '@/lang';
import type { Messages } from '@/lang/nl';

type Route = keyof Messages['takeover']['routes'];

/** Lets a new board choose how it shows that it is the bestuur (docs/ARCHITECTURE.md 4.3); the OpenCash team never grants access itself. */
export default function Overnemen({ vereniging }: { vereniging: string }) {
    const t = useMessages();
    const o = t.takeover;
    const routes = Object.keys(o.routes) as Route[];
    const [route, setRoute] = useState<Route>('approval');

    return (
        <AuthFrame title={o.title}>
            <Card>
                <CardHeader>
                    <h1 className="text-xl font-semibold">{o.title}</h1>
                    <CardDescription>
                        {vereniging} · {o.line}
                    </CardDescription>
                </CardHeader>
                <form onSubmit={(event) => event.preventDefault()} className="flex flex-col gap-6">
                    <CardContent>
                        <RadioGroup
                            value={route}
                            onValueChange={(value) => setRoute(routes.find((key) => key === value) ?? route)}
                            aria-label={o.line}
                        >
                            {routes.map((key) => (
                                <Field key={key} orientation="horizontal">
                                    <RadioGroupItem id={`route-${key}`} value={key} />
                                    <FieldLabel htmlFor={`route-${key}`} className="font-normal">
                                        {o.routes[key]}
                                    </FieldLabel>
                                </Field>
                            ))}
                        </RadioGroup>
                    </CardContent>
                    <CardFooter>
                        <Button type="submit" className="w-full">
                            {o.continue}
                        </Button>
                    </CardFooter>
                </form>
            </Card>
        </AuthFrame>
    );
}
