<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Boeken

Boeken kan de penningmeester, en elk bestuurslid dat **Mag boeken** heeft (zie [Gebruikers en rollen](./gebruikers-en-rollen.md)).

Open **Boekingen** en kies **Nieuwe boeking**. Kies bovenaan de soort boeking.

## Geld uit

Voor een uitgave: een bon, een factuur of een betaling.

1. Kies bij **Betaald van** de kas- of bankrekening.
2. Vul per regel de **Categorie** (de kostenrekening), de **Kostenplaats** en het **Bedrag** in. Met **Regel toevoegen** verdeel je een bon over meer categorieën of kostenplaatsen.
3. Vul de **Datum** en de **Omschrijving** in en kies **Boeken**.

## Geld in

Hetzelfde als Geld uit, voor ontvangsten. Kies bij **Ontvangen op** de kas- of bankrekening en per regel een batenrekening.

## Overboeking

Verplaatst geld tussen twee eigen rekeningen, zoals van de bank naar de kas. Kies **Van**, **Naar** en het bedrag.

## Memoriaal

Voor alles wat geen geld uit, geld in of overboeking is. Je vult per regel een rekening en een bedrag in bij **Debet** of **Credit**. Je kunt pas boeken als debet en credit gelijk zijn; OpenCash toont dan **In balans**.

## Btw

Is de vereniging btw-plichtig op de datum van de boeking, dan kiest elke regel van Geld uit en Geld in een **Btw**-tarief: 21%, 9% of Geen btw. Het bedrag is inclusief btw. OpenCash rekent het **Btw-bedrag** uit met het tarief van die datum.

Staat er op de bon een ander btw-bedrag, pas het dan aan. OpenCash toont **Btw wijkt af van het tarief** en vraagt een reden.

![Een nieuwe boeking Geld uit met btw](/screenshots/nieuwe-boeking-btw.png)

De btw-status stelt de penningmeester in bij **Instellingen**, **Btw en vpb**: kies een **Ingangsdatum**, kies Btw-plichtig, KOR of Niet btw-plichtig en kies **Status vastleggen**. Een eerdere status blijft gelden voor boekingen van vóór de ingangsdatum.

## Een bon of factuur toevoegen

- Bij een nieuwe boeking: kies bij **Document** de knop **Bestand kiezen of foto maken**.
- Bij een geboekte boeking: kies **Document toevoegen**.
- Eerst uploaden en later boeken: open **Documenten** en kies **Uploaden**. Het document staat onder **Nog te koppelen** tot je het aan een boeking koppelt of er een boeking van maakt met **Boeken vanuit document**. Gekoppelde documenten staan in het **Archief**.

Een document is een PDF of een foto (JPEG, PNG of WebP) van hoogstens 10 MB. Je uploadt hoogstens 5 bestanden tegelijk.

![De pagina Documenten](/screenshots/documenten.png)

## Concepten

Ben je nog niet klaar, kies dan **Bewaren als concept**. Alleen jij ziet je concepten. Een concept is nog niet geboekt en heeft geen nummer. Je vindt ze onder **Boekingen**, **Concepten**. Open een concept om het af te maken en te boeken, of verwijder het.

## Corrigeren

Een geboekte boeking verandert nooit. Klopt er iets niet, open dan de boeking en kies **Corrigeren**.

1. Pas aan wat fout was.
2. Vul een **Reden** in.
3. Kies **Corrigeren en boeken**.

OpenCash legt twee boekingen tegelijk vast: een tegenboeking die het origineel ongedaan maakt, en de verbeterde boeking. Het origineel toont daarna **Gecorrigeerd door**, de nieuwe boeking **Corrigeert**. Een boeking corrigeer je één keer; klopt de verbeterde boeking ook niet, corrigeer dan die.

![Een boeking corrigeren](/screenshots/corrigeren.png)

![Een boeking die een andere corrigeert](/screenshots/boeking.png)
