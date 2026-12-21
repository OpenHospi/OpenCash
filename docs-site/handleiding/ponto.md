<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Ponto

Met Ponto leest OpenCash de bankregels zelf in, zonder dat je afschriften uploadt. Ponto is een dienst van een andere partij. **De vereniging betaalt Ponto zelf**; de prijzen staan bij Ponto. Koppelen kan de penningmeester, nadat het OpenCash-team de vereniging heeft goedgekeurd.

## Koppelen

1. Open **Instellingen**, **Koppelingen**, kies de kaart van Ponto en kies **Koppelen**.
2. Log in bij Ponto, kies je bank en de rekeningen, en geef toestemming.
3. Je komt terug in OpenCash. Die leest de rekeningen meteen in.

![Ponto onder Koppelingen](/screenshots/nl/ponto.webp)

Elke betaal- of spaarrekening in euro wordt vanzelf een bankrekening van de vereniging. Een andere euro-rekening met IBAN voeg je zelf toe met **Voeg toe bij Bankrekeningen**; daarna leest OpenCash haar in. Een rekening zonder IBAN of in een andere munt leest OpenCash niet; de pagina zegt dat bij de rekening.

## Inlezen

OpenCash leest de geboekte regels vier keer per dag in, en meteen als je **Nu verversen** kiest. De regels komen in [Te verwerken](./te-verwerken.md). Daar staat ook het saldo volgens Ponto, met het tijdstip.

Elke rekening leest vanaf een dag die je bij **Inlezen vanaf** kiest, met **Wijzigen**. Een eerdere dag leest de regels ervoor ook in; een latere dag verwijdert geen regels. Upload je daarnaast een afschrift, dan slaat OpenCash de regels over van de dagen die Ponto inleest.

Past de bank een regel achteraf aan, dan neemt een regel die nog in Te verwerken wacht de nieuwe datum, het bedrag en de tekst over. Een regel die al geboekt is, houdt zijn waarden; Te verwerken toont dan wat de bank wijzigde, met een link naar de boeking. Corrigeer de boeking als dat nodig is en kies **Gezien**.

## Toestemming van de bank vernieuwen

De toestemming van je bank loopt na een tijd af. Vanaf twee weken ervoor toont het Overzicht een melding met **Toestemming vernieuwen**, en een week ervoor krijgt de penningmeester een e-mail. Kies **Toestemming vernieuwen** en bevestig het bij je bank. Is de toestemming verlopen, dan stopt het inlezen tot je haar vernieuwt.

Stopt het inlezen om een andere reden, bijvoorbeeld omdat Ponto niet bereikbaar is, dan zegt de melding waarom en wanneer OpenCash het laatst inlas.

## Ontkoppelen

Kies op de pagina van Ponto **Ontkoppelen**. OpenCash beëindigt de koppeling bij Ponto, zodat Ponto er niets meer voor rekent. Wat al ingelezen is, blijft staan.
