<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Begroting

De begroting zet per kostenplaats de begrote baten en lasten van een boekjaar vast. De penningmeester voert haar in bij **Instellingen**, **Begroting**. Iedereen met een rol kan haar lezen.

## Een begroting invullen

1. Kies **Nieuwe versie**. De eerste versie heet **Begroting**; kies **Opslaan**.
2. Vul per kostenplaats de **Begrote baten** en **Begrote lasten** in, en onderaan het bedrag voor **Onvoorzien**. OpenCash rekent het **Saldo** zelf uit.
3. Kies **Opslaan**.

![De begroting invullen](/screenshots/nl/begroting.webp)

Tot de ALV de begroting vaststelt, heet de versie voorlopig en kun je haar blijven wijzigen.

## Vaststellen en herbegroten

1. Heeft de ALV de begroting vastgesteld, kies dan **Vaststellen**.
2. Kies de **Datum ALV-besluit** en kies **Vaststellen**.

Een vastgestelde versie verandert niet meer. Moet er toch iets anders, kies dan **Nieuwe versie**, bijvoorbeeld een herbegroting voor de H-ALV. Die begint als kopie van de vorige versie.

## Begroting naast realisatie

Het rapport **Kostenplaatsen** onder **Rapporten** zet per kostenplaats de begroting naast wat er geboekt is, met het verschil. Een kostenplaats boven haar budget krijgt **Over budget**. Bij **Versie** kies je één versie, of **Begroting naast herbegroting**. Exporteren kan naar Excel, CSV en PDF.

![Begroting naast realisatie](/screenshots/nl/begroting-rapport.webp)

Een budget blokkeert nooit: je kunt altijd boeken, ook boven het budget. Wel waarschuwt het boekingsformulier, en het goedkeuren van een declaratie, als een kostenplaats over de waarschuwingsgrens of over budget gaat.

## Waarschuwingen en reserves

- **Waarschuwen vanaf:** het deel van de begrote lasten waarboven een kostenplaats **Bijna op** krijgt, standaard 80%. Boven 100% is ze **Over budget**.
- **Ondergrens algemene reserve:** komt de algemene reserve daaronder, dan waarschuwt de [Balans](./rapporten.md).
- **Reserveringen:** per versie plan je per bestemmingsreserve een toevoeging of onttrekking. De algemene reserve krijgt wat overblijft. Het rapport Kostenplaatsen zet ze naast wat de resultaatbestemming boekte.
