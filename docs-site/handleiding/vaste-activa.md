<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Vaste activa

Een vast activum is iets wat de vereniging jaren gebruikt, zoals een tap, een kano of een laptop. Je boekt de aankoop op een activarekening en schrijft hem over de jaren af. **Vaste activa** is het register daarvan. Iedereen met een rol leest het.

## Instellen

Onder **Instellingen vaste activa** zet de penningmeester de **Activeringsgrens**: een aankoop onder dat bedrag boek je als kosten. Daar zet je ook de **Standaard levensduur in jaren**. OpenCash vult geen grens voor je in; zolang er geen is, staat bovenaan **Geen activeringsgrens ingesteld** met de knop **Instellen**.

## Een activum maken bij de boeking

Boek je een aankoop met Geld uit of via Te verwerken op een activarekening zoals Inventaris, dan maakt OpenCash het activum met de boeking mee. Vul onder de regel de **Naam activum** en de **Jaren** in. Het activum is een roerende zaak met restwaarde 0, op de kostenplaats van de regel, met de btw van de boeking. Kan het activum niet gemaakt worden, dan wordt ook de boeking niet geboekt. Zie [Boeken](./boeken.md).

## Een activum maken van een eerdere boeking

Een regel op een activarekening zonder activum, zoals uit een memoriaal, staat onder **Nog geen activum**.

![De pagina Vaste activa](/screenshots/nl/vaste-activa.webp)

1. Kies bij de regel **Activum maken**. De naam komt uit de omschrijving van de boeking.
2. Kies de **Soort**, de **Kostenplaats**, de **Levensduur in jaren** en de **Restwaarde**. Had de regel een kostenplaats, dan staat die er al.
3. Is de vereniging btw-plichtig, vul dan de **Btw op de aankoop** in en **Waarvan afgetrokken**. Dat is nodig voor de herziening van de btw. Heeft de boeking een eigen btw-regel, dan staat dat bedrag er al.
4. Kies **Activum maken**.

Ligt het bedrag onder de activeringsgrens, dan staat bij de regel **Onder de grens** met de knop **Naar kosten**. Die opent de correctie van de boeking, waarin je de regel op een kostenrekening zet.

Een activum uit de beginbalans maak je op dezelfde manier, van de regel van de beginbalans. Een activum dat je per ongeluk maakte, verwijder je met **Activum verwijderen**, zolang er niets voor geboekt is.

Het register toont per activum de **Aanschafprijs**, het **Afgeschreven** bedrag en de **Boekwaarde**, en per rekening of het register **Sluit aan op de balans**.

## Afschrijven

Eén keer per boekjaar boekt de penningmeester de afschrijving van alle activa in één boeking: kies bij **Afschrijving** van het boekjaar **Afschrijving boeken**. OpenCash rekent lineair af.

## Afvoeren of verkopen

Verkoop je een activum of gooi je het weg, kies dan in het menu **⋯** van het activum **Afvoeren of verkopen**.

1. Vul de **Datum** in, en bij een verkoop de **Opbrengst** en **Ontvangen op**. Is de verkoop belast, vink dan **Btw berekend over de verkoop** aan.
2. Kies **Verschil berekenen**. OpenCash toont de **Boekwinst** of het **Boekverlies**.
3. Kies **Afvoeren boeken**.

## Herziening btw

Een btw-plichtige vereniging die btw aftrok op een activum, kijkt elk jaar van de herzieningstermijn of dat aftrekrecht nog klopt. Het rapport **Herziening btw** onder **Rapporten** stelt het aftrekrecht van het boekjaar voor uit het grootboek. Neem het voorstel over of wijk ervan af met een reden, en kies **Vaststellen**. OpenCash rekent dan per activum de herziening uit.
