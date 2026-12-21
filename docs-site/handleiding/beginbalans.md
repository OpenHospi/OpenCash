<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Beginbalans

De beginbalans zet de saldi van het vorige boekjaar in OpenCash, zodat je eerste boekjaar met de goede bedragen begint. De penningmeester voert hem één keer in, voor het eerste boekjaar.

![De beginbalans invullen](/screenshots/nl/beginbalans.webp)

1. Open **Boekingen** en kies **Beginbalans**. De knop staat in het eerste boekjaar.
2. Vul per balansrekening het **Beginsaldo** in, zoals het op de balans van vorig jaar staat. Laat een rekening zonder saldo leeg.
3. Kijk onderaan naar het **Totaal**. Je kunt pas boeken als debet en credit gelijk zijn; OpenCash toont dan **In balans**.
4. Kies **Boeken**.

De beginbalans wordt één boeking op de eerste dag van het boekjaar. Voeg de getekende balans van vorig jaar toe als document bij die boeking. Klopt er later iets niet, corrigeer de boeking dan zoals elke andere (zie [Corrigeren](./boeken.md#corrigeren)).

Iedereen met een rol kan de beginbalans lezen, ook de kascommissie.

## Overstappen vanuit een ander pakket

Kwam je boekhouding uit een ander pakket, lees dan de XML Auditfile Financieel (XAF 4.0 of 3.2) daarvan in. Dat bestand maakt elk boekhoudpakket voor de Belastingdienst. Doe dat voordat je iets boekt; waar je het bestand in je pakket maakt, staat in [Overstappen van een ander pakket](./overstappen.md).

1. Open **Boekingen**, **Beginbalans** en kies **XAF inlezen**.
2. Stap je midden in het boekjaar over, kies dan de **XAF van dit boekjaar tot de overstap** en de **Eerste dag in OpenCash**. Kies daaronder de **XAF van het laatst afgesloten boekjaar**.
3. Kies **Inlezen**. OpenCash controleert het bestand en noemt de regel van een fout.
4. Kies per **Rekening in het bestand** een **OpenCash-rekening**, of een nieuwe met een RGS-code. Doe hetzelfde voor de kostenplaatsen, projecten (worden subkostenplaatsen) en btw-codes in het bestand. Weet je wanneer je een tijdvak aangaf, vul dan onder **Btw-aangiften in het vorige pakket** de datum in.
5. Kies **Koppeling bevestigen en boeken**.

De beginbalans komt dan uit het bestand. Bij een overstap midden in het jaar blijven de boekingen van vóór de overstap als historie staan en boekt OpenCash vanaf de eerste dag. Klopt het bestand niet, kies dan **Bestand verwijderen** en begin opnieuw. Het bestand zelf gaat mee in de [export](./export-en-opzeggen.md) van dat boekjaar.
