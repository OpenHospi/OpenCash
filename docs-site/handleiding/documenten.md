<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Documenten

Onder **Documenten** staan de bonnen, facturen en andere stukken van de boekhouding. OpenCash bewaart ze versleuteld met de eigen sleutel van je vereniging. Iedereen met een rol leest ze; wie mag boeken, uploadt.

![De pagina Documenten](/screenshots/nl/documenten.webp)

Een document is een PDF of een foto (JPEG, PNG, WebP of HEIC) van hoogstens 10 MB. Je uploadt hoogstens 5 bestanden tegelijk. Een PDF met een wachtwoord en een bestand met bekende malware weigert OpenCash.

## Uploaden en later boeken

<video controls preload="metadata" width="1440" height="900" aria-label="Video: een factuur uploaden en boeken vanuit het document">
  <source src="/videos/nl/boeken-vanuit-document.webm" type="video/webm">
  <track kind="captions" src="/videos/nl/boeken-vanuit-document.vtt" srclang="nl" label="Nederlands" default>
</video>

1. Kies **Uploaden** en kies de bestanden.
2. Vul eventueel **Bedrag, datum en tegenpartij** in zoals ze op het document staan. Dan stelt OpenCash een bankregel voor.
3. Het document staat onder **Nog te koppelen**.

Daarna kun je:

- **Boeken vanuit document:** een nieuwe boeking die begint met de datum en het bedrag die je typte, met het document erbij. Het formulier toont of de regels kloppen met het document.
- **Koppelen** aan een bestaande boeking.

Een document bij een boeking toevoegen kan ook op de boeking zelf, met **Document toevoegen**, of bij een nieuwe boeking met **Bestand kiezen of foto maken**.

## Koppelen aan een bankregel

Heeft het document een bedrag, dan zoekt OpenCash in [Te verwerken](./te-verwerken.md) de bankregel met dat bedrag die het dichtst bij de datum ligt, en toont hem als **Voorstel**. De penningmeester kiest **Koppelen**: dat boekt de bankregel en voegt het document toe in één stap.

## Archief

Gekoppelde documenten staan in het **Archief**. Zoek op naam, tegenpartij of boeking, kies met de filters **Status** en **Kostenplaats**, en stel met **Datum** een periode en met **Bedrag** het bedrag van de boeking in. Klik op een kolomkop om te sorteren; de lijst toont 50 documenten per pagina. Open een document om de pagina's te zien, of kies **Downloaden**.

## Bewaren

Bij elk document staat tot wanneer OpenCash het bewaart: standaard 7 jaar na het boekjaar. Een contract, een lening of een andere afspraak die langer loopt, geef je **Actueel tot**: een datum of **Nog lopend**. Dan bewaart OpenCash het tot 7 jaar na het boekjaar van die datum. De documenten van een vast activum blijven zolang het activum op de balans staat. Zie ook [Export en opzeggen](./export-en-opzeggen.md#bewaren-en-verwijderen).
