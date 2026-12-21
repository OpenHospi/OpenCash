<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Boeken

Boeken kan de penningmeester, en elk bestuurslid dat **Mag boeken** heeft (zie [Gebruikers en rollen](./gebruikers-en-rollen.md)).

Open **Boekingen** en kies **Nieuwe boeking**. Kies bovenaan de soort boeking.

## Geld uit

Voor een uitgave: een bon, een factuur of een betaling.

1. Vul de **Datum** in en kies bij **Betaald van** de kas- of bankrekening.
2. Vul per regel de **Categorie** (de kostenrekening), de **Kostenplaats**, eventueel de **Subkostenplaats**, en het **Bedrag incl. btw** in. Met **Regel toevoegen** verdeel je een bon over meer categorieën of kostenplaatsen.
3. Vul de **Omschrijving** in en kies **Boeken**.

![Een nieuwe boeking Geld uit, verdeeld over twee regels met 9% en 21% btw](/screenshots/nl/nieuwe-boeking.webp)

Kies je als categorie een activarekening, zoals Inventaris, dan maak je met de boeking ook het vaste activum. Onder de regel staan dan **Naam activum**, met de omschrijving als naam, en **Jaren**, uit de instellingen van Vaste activa. De regel heeft een kostenplaats nodig. Zie [Vaste activa](./vaste-activa.md).

Staat er een activeringsgrens ingesteld, dan zie je onder de regel een hint: **Onder de activeringsgrens** bij een klein bedrag op een activarekening, en **Boven de activeringsgrens** bij een groot bedrag op Kleine aanschaffingen. Met de knop ernaast zet je de regel op de andere rekening. Je mag de hint negeren.

## Geld in

Hetzelfde als Geld uit, voor ontvangsten. Kies bij **Ontvangen op** de kas- of bankrekening en per regel een batenrekening.

## Overboeking

Verplaatst geld tussen twee eigen rekeningen, zoals van de bank naar de kas. Kies **Van**, **Naar** en het bedrag.

## Memoriaal

Voor alles wat geen geld uit, geld in of overboeking is. Je vult per regel een rekening en een bedrag in bij **Debet** of **Credit**. Je kunt pas boeken als debet en credit gelijk zijn; OpenCash toont dan **In balans**.

## Btw

Is de vereniging btw-plichtig op de datum van de boeking, dan kiest elke regel van Geld uit en Geld in een **Btw**-tarief: 21%, 9% of Geen btw. Het bedrag is inclusief btw. OpenCash rekent het **Btw-bedrag** uit met het tarief van die datum.

Staat er op de bon een ander btw-bedrag, pas het dan aan. OpenCash toont **Btw wijkt af van het tarief** en vraagt een reden.

De btw-status stelt de penningmeester in bij **Instellingen**, **Btw en vpb** (zie [Btw en vpb](./btw-en-vpb.md)).

## Een bon of factuur toevoegen

Bij **Document** kies je **Bestand kiezen of foto maken**. Dat kan op elke soort boeking. Heb je de bon al geüpload, boek dan vanuit het document: de bon staat dan naast het formulier. Zie [Documenten](./documenten.md).

![Een boeking vanuit een geüploade bon, met de bon naast het formulier](/screenshots/nl/boeken-vanuit-document.webp)

## Concepten

Ben je nog niet klaar, kies dan **Bewaren als concept**. Alleen jij ziet je concepten. Een concept is nog niet geboekt en heeft geen nummer. Je vindt ze onder **Boekingen**, **Concepten**. Open een concept om het af te maken en te boeken, of verwijder het.

## Corrigeren

Een geboekte boeking verandert nooit. Klopt er iets niet, open dan de boeking en kies **Corrigeren**.

![Een correctie op een geboekte boeking invullen](/screenshots/nl/corrigeren.webp)

1. Pas aan wat fout was.
2. Vul een **Reden** in.
3. Kies **Corrigeren en boeken**.

OpenCash legt twee boekingen tegelijk vast: een tegenboeking die het origineel ongedaan maakt, en de verbeterde boeking. Het origineel toont daarna **Gecorrigeerd door**, de nieuwe boeking **Corrigeert**. Een boeking corrigeer je één keer; klopt de verbeterde boeking ook niet, corrigeer dan die.

![Een boeking die een andere corrigeert](/screenshots/nl/boeking-correctie.webp)

## Kopiëren en herhalen

- **Kopiëren** op een geboekte boeking opent een nieuwe boeking met dezelfde regels.
- **Herhalen** op het formulier van een nieuwe boeking bewaart het als terugkerende boeking: kies **Hoe vaak** (Elke maand, Elk kwartaal of Elk jaar), en eventueel een einddatum en het IBAN van de tegenpartij. Dat doet de penningmeester. Op elke datum staat de boeking klaar in [Te verwerken](./te-verwerken.md), om te boeken of over te slaan. Je ziet ze onder **Boekingen**, **Terugkerend**, waar je er een ook stopt.

## Gegevens verwijderen

Staat er een persoonsgegeven in een geboekte boeking dat er niet in hoort, dan haalt de penningmeester het eruit met **Gegevens verwijderen**. Kies **Wat** (de omschrijving, de reden, de bestandsnaam of tegenpartij van een document, of één pagina) en **Waarom**. De tekst wordt `[verwijderd]` en een pagina wordt leeg. Bedragen, rekeningen en datums blijven staan.

## Boekingen terugvinden

**Boekingen** toont de boekingen van het boekjaar uit de bovenbalk, de nieuwste eerst. Zoek op omschrijving of nummer, of kies met de filters een of meer waarden van **Kostenplaats**, **Soort** (Geld uit, Geld in, Overboeking of Memoriaal) en **Correctie**. Elke waarde toont hoeveel boekingen je ermee krijgt. Klik op een kolomkop om te sorteren, en op een boeking om haar te openen. De lijst toont 50 boekingen per pagina; zoekopdracht, filters, sortering en pagina blijven staan als je terugbladert of de link deelt.
