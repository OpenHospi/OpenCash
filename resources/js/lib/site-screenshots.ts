// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

// The screens of the synthetic vereniging of the fixture pages, taken by scripts/site/screenshots.mjs.
import overzichtDark from '../../images/site/overzicht-dark.webp';
import overzichtLight from '../../images/site/overzicht-light.webp';
import boekenDark from '../../images/site/boeken-dark.webp';
import boekenLight from '../../images/site/boeken-light.webp';
import begrotingDark from '../../images/site/begroting-dark.webp';
import begrotingLight from '../../images/site/begroting-light.webp';
import declaratiesDark from '../../images/site/declaraties-dark.webp';
import declaratiesLight from '../../images/site/declaraties-light.webp';
import rapportDark from '../../images/site/rapport-dark.webp';
import rapportLight from '../../images/site/rapport-light.webp';
import gebruikersDark from '../../images/site/gebruikers-dark.webp';
import gebruikersLight from '../../images/site/gebruikers-light.webp';
import documentenDark from '../../images/site/documenten-dark.webp';
import documentenLight from '../../images/site/documenten-light.webp';
import teVerwerkenDark from '../../images/site/te-verwerken-dark.webp';
import teVerwerkenLight from '../../images/site/te-verwerken-light.webp';
import koppelingenDark from '../../images/site/koppelingen-dark.webp';
import koppelingenLight from '../../images/site/koppelingen-light.webp';
import declaratiesTelefoonDark from '../../images/site/declaraties-telefoon-dark.webp';
import declaratiesTelefoonLight from '../../images/site/declaraties-telefoon-light.webp';
import type { Screenshot } from '@/components/site';

/** Every screenshot the public site shows, by screen. */
export const screenshots = {
    overzicht: { light: overzichtLight, dark: overzichtDark, width: 1440, height: 900 },
    boeken: { light: boekenLight, dark: boekenDark, width: 1280, height: 800 },
    begroting: { light: begrotingLight, dark: begrotingDark, width: 1280, height: 800 },
    declaraties: { light: declaratiesLight, dark: declaratiesDark, width: 1280, height: 800 },
    rapport: { light: rapportLight, dark: rapportDark, width: 1280, height: 800 },
    gebruikers: { light: gebruikersLight, dark: gebruikersDark, width: 1280, height: 800 },
    documenten: { light: documentenLight, dark: documentenDark, width: 1280, height: 800 },
    teVerwerken: { light: teVerwerkenLight, dark: teVerwerkenDark, width: 1280, height: 800 },
    koppelingen: { light: koppelingenLight, dark: koppelingenDark, width: 1280, height: 800 },
    declaratiesTelefoon: { light: declaratiesTelefoonLight, dark: declaratiesTelefoonDark, width: 390, height: 640 },
} satisfies Record<string, Screenshot>;
