// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

// The screens of the synthetic vereniging of the fixture pages, taken by scripts/site/screenshots.mjs.
import type { Screenshot } from '@/components/site';

const files = import.meta.glob<string>('../../images/site/*.webp', { eager: true, import: 'default' });

function file(name: string): string {
    const url = files[`../../images/site/${name}.webp`];
    if (!url) {
        throw new Error(`No screenshot ${name}`);
    }
    return url;
}

/** Returns a screen in both themes, with the 720 px versions of a screen wider than that. */
function shot(name: string, width: number, height: number): Screenshot {
    const small = width > 720;
    return {
        light: file(`${name}-light`),
        dark: file(`${name}-dark`),
        lightSmall: small ? file(`${name}-light-720`) : undefined,
        darkSmall: small ? file(`${name}-dark-720`) : undefined,
        width,
        height,
    };
}

/** Every screenshot the public site shows, by screen. */
export const screenshots = {
    overzicht: shot('overzicht', 1440, 900),
    boeken: shot('boeken', 1280, 800),
    begroting: shot('begroting', 1280, 800),
    declaraties: shot('declaraties', 1280, 800),
    rapport: shot('rapport', 1280, 800),
    gebruikers: shot('gebruikers', 1280, 800),
    documenten: shot('documenten', 1280, 800),
    teVerwerken: shot('te-verwerken', 1280, 800),
    koppelingen: shot('koppelingen', 1280, 800),
    declaratiesTelefoon: shot('declaraties-telefoon', 390, 640),
};
