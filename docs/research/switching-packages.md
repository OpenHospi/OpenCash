<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Switching to OpenCash from another bookkeeping package

Date: 2026-12-20. The owner asked (2026-12-20) that a vereniging can switch to
OpenCash from the packages verenigingen use most, naming SnelStart,
e-Boekhouden.nl, Moneybird and Exact Online. OpenCash reads an XML Auditfile
Financieel 4.0 (XAF) for the chart of accounts, the beginbalans and the
history up to the switch date (`docs/ARCHITECTURE.md` 4.12, "Overstap met XAF").
This page records, per package, whether and how it exports an XAF, which
version, and what the file holds, from the package's own help pages and the
Belastingdienst's ODB publications. Every page was read on 2026-12-20 with the
user agent `opencash-check`. A package's statement about itself is the
package's own claim; no real administration was exported or read.

## 1. The format and the deadline

- **XAF 4.0 replaces 3.2.** ODB, "Achtergrond informatie XAF4.0"
  (<https://odb.belastingdienst.nl/auditfiles/achtergrond-informatie-xaf4-0/>,
  published 2025-02-20): "Deze versie is een doorontwikkeling van versie 3.2,
  die dateert uit 2014." The Toelichting of the 4.0.3 package (section 6)
  gives 90 fields in 4.0 against 250 in 3.2.
- **From 2027-01-01 only 4.0.** ODB, "Belangrijke update: Uitfasering oude
  Auditfiles Financiëel XAF per 01-01-2027"
  (<https://odb.belastingdienst.nl/belangrijke-update-uitfasering-oude-auditfiles-financieel-xaf-per-01-01-2027/>,
  published 2026-04-22): "Vanaf 1 januari 2027 wordt uitsluitend het formaat
  XAF 4.0 geaccepteerd voor aanlevering. Oudere versies zijn vanaf die datum
  niet meer gewenst." and "RGS is géén blokkade voor de overstap naar 4.0.
  Alleen als RGS al in de software aanwezig is, moet dit worden meegeleverd."
  The rule binds what a package delivers to the Belastingdienst; it does not
  stop a package from still offering 3.2 next to 4.0.
- **The 3.2 schema is no longer on ODB.** The ODB documentation lists only the
  4.0.3 package for the Auditfile Financieel
  (<https://odb.belastingdienst.nl/documentatie/?_sf_doelgroep=Auditfiles&_sf_berichtstroom=Auditfile%20Financieel>).
  The 4.0.3 package holds `XMLAuditfileXAF_4.0_met_revisie_naar_XAF_3.2.pdf`,
  the 3.2 functional specification with the changes to 4.0 marked (cached
  under `.vendor-cache/belastingdienst/`, not committed: "© XML Platform").
  The 3.2 XSD itself is not in it, and the historical download at ictplaza.nl
  answers 403.
- **A file may be split.** Toelichting 4.0, section 1.4, "Opdelen in meerdere
  bestanden": the first file holds the header and everything but
  `transactions`; continuation files hold whole transactions and open with the
  comment `Vervolgbestand x van y`. OpenCash joins them back into one file
  (#1182).

## 2. Per package

| Package | Where the export is | Versions its own page names | Source |
|---|---|---|---|
| Moneybird | Instellingen, Boekhouding, Boekhouding exporteren, Auditfile; the file arrives under the bell icon | 3.2 and 4.0 through the API (`version`, default `3.2`, added 2026-09-29); the help page names no version | [Helpcenter "Auditfile"](https://www.moneybird.nl/helpcenter/nl/articles/207972-auditfile), [API "Reports"](https://developer.moneybird.com/api/reports), [API changelog](https://developer.moneybird.com/llms-full.txt) |
| e-Boekhouden.nl | Beheer, Exporteren, Auditfile; choose the boekjaar or period, then per week or per month, then the version | "Versie 2.0" and "Versie 3.2"; 4.0 is not named | [Boekhoudtermen "Auditfile"](https://www.e-boekhouden.nl/boekhoudtermen/auditfile) |
| SnelStart (Web and Polaris) | SnelStart Web: Bestanden downloaden, choose the boekjaar, tick Auditfiles; a mail with a download link follows within 24 hours. Polaris: the gear, Auditfile, which opens SnelStart Web | "Auditfiles V3.2", with V3.1 as an alternative; 4.0 is not named | [Bestanden en bijlagen downloaden in SnelStart Web](https://kennispleinweb.snelstart.nl/nl/bestanden-en-bijlagen-downloaden-in-snelstart-web), [RGS Brugstaat en auditfile vanuit Polaris](https://kennisplein.snelstart.nl/snelstartpolaris/hoe-download-ik-een-rgs) |
| Exact Online | Not confirmed: the Exact Online knowledge base page "Export accounting transactions file" renders only with JavaScript and could not be read | Not confirmed | [Exact Online knowledge base](https://support.exactonline.com/community/s/article/All-All-HNO-Reference-general-importexport-gen-impexp-auditfilefrr?language=en_GB) |
| Visma eAccounting | Exporteer Auditfile | 4.0.3 since 2026-06-03, before that 3.2; a Referentiecode on an account goes out as `RGScode` | [Productnieuws 2026-06-03](https://eaccounting.nl/productnieuws/exportbestand-auditfile-bijgewerkt-naar-versie-xaf-4.0) |
| Conscribo | Instellingen, Inrichting, Backup en import; choose one of the XAF formats and a booking period | The page names no version | [Handleiding "De boekhouding exporteren en importeren met XAF"](https://www.conscribo.nl/handleiding/Conscribo_algemeen/Inrichting_en_beheer/de_boekhouding_exporteren_naar_xaf_formaat.html/) |

Twinfield and King: no help page of either package was found that describes
an XAF export, so neither is in the table. Exact Globe and Exact Compact
document XAF 2.0 and 3.1 only (productupdates.exact.com), and are desktop
packages for companies rather than verenigingen.

Which packages verenigingen use most has no public count. e-Boekhouden.nl
publishes a factsheet for verenigingen
(<https://www.e-boekhouden.nl/Userfiles/Factsheet_Verenigingen(4).pdf>) and
Conscribo sells to verenigingen only; the owner named the other four.

### What each file holds

- **Moneybird.** A grootboekcode is required on every category and must be
  unique, or the export refuses; the RGS code is optional ("Je kunt geen
  auditfile afleveren zonder deze codes"). "Soms bevat een auditfile geen
  informatie over de resultatenrekening" when the jaarafsluiting was made
  before the download, so the help page says to download before closing. A
  file over 500 MB comes as a zip holding the `.xaf`.
- **e-Boekhouden.nl.** The page lists company details, ledger entries,
  creditors and debtors and the bookings per period, and says the content
  differs per package.
- **SnelStart.** The Polaris page says the file "bevat alle gegevens over
  boekingen in een bepaalde periode, meestal van één boekjaar". SnelStart
  announced RGS in its 3.2 file
  (<https://www.snelstart.nl/blog/volgende-stap-rgs-auditfile-3.2-in-snelstart>).
- **eAccounting.** RGS codes from the Referentiecode; nothing on the
  opening balance or relaties.
- **Conscribo, Exact Online.** Not stated on a page that could be read.

No package page states whether its file carries `costs`/`cost` codes for
kostenplaatsen, an `openingBalance`, or `customersSuppliers` with open items.
The XAF 4.0 XSD allows all three: `customerSupplier` with `opBalDesc` and
`clBalDesc`, and `custSupID` and `invRef` on a `trLine`.

## 3. What OpenCash reads today, and the gaps

OpenCash validates a 4.0 file against the XAF 4.0 XSD and a 3.2 file against
the structure its functional specification states, and reads `generalLedger`,
`vatCodes`, `openingBalance` and `transactions` with `cost` and `project` (in
3.2 `costID` and `projID`, the RGS code from the taxonomy's `conceptRef`, and
an opening balance carried as transactions of period 0)
(`crates/opencash-xaf/src/read.rs`). It reads no `customersSuppliers` and no
`custSupID` or `invRef`.

| Package | Works now | Gap |
|---|---|---|
| Moneybird | Yes, in 4.0 or 3.2 | Download before the jaarafsluiting, or the result accounts may be missing |
| eAccounting | Yes (4.0.3) | None found |
| e-Boekhouden.nl | Yes, with "Versie 3.2" (re-checked 2026-12-20: the page still names 2.0 and 3.2 only) | A 2.0 file is refused with its version |
| SnelStart | Yes, with "Auditfiles V3.2" (re-checked 2026-12-20: the page still names V3.2 and V3.1 only) | A 3.1 file is refused with its version |
| Exact Online, Conscribo | Unknown | The version could not be confirmed |

The gaps that follow:

1. **A 3.x file is refused with "Dit is geen geldig XAF 4.0-bestand" and a
   line number**, which does not tell the penningmeester to export 4.0. The
   reader can name the version from the root's namespace (#1178).
2. **Reading XAF 3.2** serves e-Boekhouden.nl and SnelStart, which still
   offer only 3.2. ODB no longer publishes the 3.2 XSD, so the reader holds
   the structure of the 3.2 functional specification as code (#1180).
3. **Relaties and their openstaande posten** (`customersSuppliers`,
   `custSupID`, `invRef`) are not carried over; the beginbalans has one saldo
   on Debiteuren and one on Crediteuren. Whether to bring the relaties (with
   their names, e-mail addresses and IBANs) and the open items into OpenCash
   is a product choice for the owner (#1181).
4. **A split file** (`Vervolgbestand x van y`): OpenCash takes the first file
   with its continuation files and joins them (#1182). A vereniging's year is a
   few megabytes, so a package rarely splits it.
5. **The order of the steps.** The switch works only while the first boekjaar
   is open and has no booking (`docs/ARCHITECTURE.md` 4.12, "Overstap met XAF").
   The Handleiding and the app have to put the XAF first, before anything is
   booked (#1177, #1179).
6. **Documents.** XAF carries a `docRef` per line, never the document. Whether
   OpenCash should take the bonnen and facturen from the old package is a
   product choice for the owner.
