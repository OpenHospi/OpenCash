<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Bankrekeningen en afschriften

De bankregels komen in OpenCash met een afschrift dat je bij je bank downloadt en hier uploadt, of vanzelf via [Ponto](./ponto.md). Uploaden kan altijd, ook naast Ponto.

## Een bankrekening toevoegen

De penningmeester legt elke rekening van de vereniging vast bij **Instellingen**, **Bankrekeningen**. Een kas zet je aan in het [rekeningschema](./rekeningschema-en-boekjaren.md).

![Bankrekeningen in de instellingen](/screenshots/nl/bankrekeningen.webp)

1. Kies **Rekening toevoegen**.
2. Kies de **Grootboekrekening** van de bank, vul het **IBAN** in en kies eventueel een **Kostenplaats (optioneel)**, als de rekening van één commissie is. De lijst toont de bankrekeningen die aan staan in het rekeningschema en nog geen IBAN hebben.
3. Vink **Deze rekening staat op naam van de vereniging.** aan en kies **Rekening toevoegen**.

Een privérekening van een bestuurslid hoort hier niet. OpenCash herkent de bank aan het IBAN en toont haar logo.

## Welke banken

OpenCash leest het formaat **camt.053** (ook geschreven als CAMT.053). Dat bieden deze banken:

| Bank | Bijzonderheden |
|---|---|
| ABN AMRO | Zie [Exporteren naar je boekhoudprogramma](https://www.abnamro.nl/nl/zakelijk/internet-bankieren/bestanden-downloaden.html) van ABN AMRO. |
| ING | Kies bij het downloaden van de af- en bijschrijvingen het formaat CAMT.053. |
| Rabobank | Zie [Informatie over bestandsformaten](https://www.rabobank.nl/bedrijven/service/online-bankieren/informatie-over-bestandsformaten) van de Rabobank. |
| de Volksbank: ASN Bank, SNS, RegioBank | De download van ASN Bank is een ZIP-bestand; upload dat zoals het is. |
| Triodos Bank | Kies bij het downloaden het formaat CAMT.053. |

bunq en Qonto worden niet ondersteund: zij publiceren geen beschrijving van hun exportformaat, en OpenCash bouwt een lezer alleen tegen zo'n beschrijving. CSV en MT940 leest OpenCash ook niet. Gebruik voor deze banken Ponto, als je bank daar is aangesloten.

## Een afschrift downloaden en uploaden

<video controls preload="metadata" width="1440" height="900" aria-label="Video: een afschrift uploaden en de bankregels boeken">
  <source src="/videos/nl/afschrift-verwerken.webm" type="video/webm">
  <track kind="captions" src="/videos/nl/afschrift-verwerken.vtt" srclang="nl" label="Nederlands" default>
</video>

1. Download in het internetbankieren van je bank de af- en bijschrijvingen van een periode, in het formaat camt.053. Begin waar het vorige afschrift ophield.
2. Open in OpenCash **Boekingen**, **Te verwerken** en kies **Afschrift uploaden**.
3. Kies het bestand: één camt.053-bestand, of een ZIP-bestand met camt.053-bestanden, samen hoogstens 10 MB.

Alleen de penningmeester uploadt. OpenCash leest elke regel één keer: upload je hetzelfde afschrift nog eens, dan komt er niets dubbel bij. De regels wachten daarna in [Te verwerken](./te-verwerken.md).

OpenCash weigert:

- een afschrift van een rekening die niet bij **Bankrekeningen** staat;
- een ZIP-bestand met een wachtwoord, of met een archief erin;
- een bestand met bekende malware.

Sluit een afschrift niet aan op het vorige, dan toont Te verwerken **Het afschrift sluit niet aan op het vorige.** Upload dan het afschrift van de ontbrekende dagen.

## Saldo controleren

Bovenaan Te verwerken staat per rekening het **Saldo bank** van het laatste afschrift, het **Saldo grootboek** en het **Verschil**. Is alles verwerkt, dan toont het **Sluit aan**.
