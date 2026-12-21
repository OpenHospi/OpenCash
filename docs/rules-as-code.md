<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Rules as code: from vendored sources to generated rules

This page describes how OpenCash turns the rules of the Belastingdienst and
other bodies into code, and which source governs which rule.
`docs/ARCHITECTURE.md` 4.6 records the decision. No specification governs
this design: it is our own. Every rule it generates cites the law,
publication or specification it comes from.

## The idea

A fiscal or legal rule OpenCash applies (a rate, a threshold, a period, a
report line) is data generated from a pinned source, never a constant typed
from memory. `scripts/vendor/*.sh` vendors the sources under `docs/specs/`
at the pins in `docs/VERSIONS.md` (`.claude/rules/vendored-inputs.md`). A
generator under `scripts/rules/` reads the vendored text, finds the article
or table it needs, and writes a module that opens with an `@generated`
marker. Python's standard library only; run each with `python3 -I`.

## The generators

| Generator | Reads | Writes |
|---|---|---|
| `btw-rubrieken.py` | every ODB package `belastingdienst/odb/Omzetbelasting-Aangifte-<year>-*`: the Berichtpresentatie (sheet "OB A&S"), each element checked against the package's gegevensspecificatie (GSP CSV); the Belastingdienst page `sv-invullen-rubrieken.html` for the rounding to whole euros in the vereniging's favour | `src/rules/btw_rubrieken.rs`, one form per package and `ROUNDING_SOURCE`; `resources/js/lib/btw-rubrieken.ts`, the Dutch labels the UI shows |
| `btw-tarieven.py` | every toestand of the Wet OB 1968 (`BWBR0002629`) for art. 9 lid 1 and lid 2 onder a; the Uitvoeringsbesluit OB 1968 (`BWBR0002633`) art. 5a for the rounding to whole cents | `src/rules/btw_tarieven.rs` |
| `herziening.py` | every toestand of the Uitvoeringsbeschikking OB 1968 (`BWBR0002634`) art. 13 (years, shares, the least vergoeding of an investeringsdienst, the tolerance and the KOR floor of lid 4); Wet OB 1968 art. 34a for the bewaartermijn of an onroerende zaak | `src/rules/herziening.rs` |
| `vrijwilligersregeling.py` | every toestand of the Wet LB 1964 (`BWBR0002471`) art. 2 lid 6; the Belastingdienst pages `sv-vrijwilligersregeling*.html` for the hourly norms, which no law states, checked against the law's limits | `src/rules/vrijwilligersregeling.rs`, per calendar year from 2024 |
| `bank-transaction-codes.py` | the ISO 20022 Bank Transaction Codes external code sets, Version 8.0 (cache only, `.vendor-cache/bank-formats/`) | `resources/js/lib/bank-transaction-codes.ts`, the family codes only; the labels live in `resources/js/lang/` |

`src/rules/mod.rs` holds the hand-written types the generated tables fill.

## How a rule carries its source and validity

- **Source.** Each generated Rust module lists every file it read with its
  sha256 (`SOURCES`, or `sources` per btw form). Each rule names its article
  and file, for example `Wet OB 1968 art. 9 lid 1
  (BWBR0002629_2026-01-01_0.xml)`. The bank code list names its version and
  the source's sha256 in its header.
- **Validity.** A rule from a law is valid from the article's `inwerking`
  date until the next toestand that changes it; the last has no end. A btw
  form is valid for the tijdvakken of the year its package names, so
  OB aangifte 2026 (NT20) and 2027 (NT21) stand side by side. The limits of
  the vrijwilligersregeling hold for one calendar year, because lid 7
  replaces them each year; a year no toestand starts stays unknown.
- **Refusal.** A generator stops with an error when the cited article or
  table is missing, when its wording no longer matches what the generator
  reads, when two packages serve one tax year, or when the packages label
  their rubrieken differently.

## How the checks work

- `tests/it/btw_rubrieken.rs`, `btw_tarieven.rs`, `herziening.rs` and
  `vrijwilligersregeling.rs` hash every file in `SOURCES` against the
  vendored bytes, so a re-vendored law fails `cargo test` until its
  generator runs again. The btw test also checks that the UI labels match
  the forms.
- `resources/js/bank-transaction-codes.test.ts` checks that every family
  has a Dutch and an English label.
- `scripts/checks/versions.sh` hashes every vendored byte against
  `docs/VERSIONS.md` and its `PROVENANCE.md`.
- The `generated_file_guard.sh` hook refuses a hand edit of a file with an
  `@generated` marker; change the source or the generator and regenerate.
- The Belastingdienst pages are pinned by sha256. When one changes, the
  vendor run fails and the page is read against this page before re-pinning.

A pin bump is deliberate: rerun the vendor script, read what changed in
every cited article, run the generator, and change the rule or accept it in
the same pull request. A new toestand is added as a new file next to the
old one, never swapped in place, so a booking from an earlier year keeps
that year's rule.

## Which source governs which rule

Law goes before the Belastingdienst's specifications, which go before its
guidance. Guidance never overrides law; a disagreement is an issue to raise.

| Rule area | Governing source (corpus) | Supporting source |
|---|---|---|
| Ondernemer for the btw (art. 7), tarieven, vrijstellingen (art. 11 lid 1 sub e, f with Uitvoeringsbesluit art. 7, sub v with Uitvoeringsbeschikking art. 7a) | Wet OB 1968 with its Uitvoeringsbesluit and Uitvoeringsbeschikking (`wetten-overheid`) | pages `btw-*`, `sv-omzet-en-btw` |
| KOR (art. 25 and 25a) | Wet OB 1968 | `btw-kor*` pages |
| Aangiftetijdvak and payment | Uitvoeringsregeling AWR 1994 art. 25, AWR art. 19 | `btw-aangiftetijdvak` |
| Corrections and suppletie | AWR art. 10a lid 1 | `btw-aangifte-corrigeren` |
| OB aangifte rubrieken 1a to 5g, their content and rounding | ODB gegevensspecificatie and Berichtpresentatie OB (`belastingdienst/odb`) | NT21 OB entry point (`sbr-nt`, cache only); `btw-aangifte-invullen` |
| Vpb-plicht and vrijstelling of a vereniging | Wet Vpb 1969 art. 2 lid 1 sub e and lid 8, art. 6 | `sv-winst-en-vpb`, `vpb-sv-*` |
| Vpb aangifte lines | ODB VPB gegevensspecificatie with RegelSpraak and its parameters sheet | NT21 VPB entry point |
| Administratie- and bewaarplicht | AWR art. 52 lid 4; BW 2:10 lid 3; Wet OB 1968 art. 34a | `administratie-bewaren` |
| Jaarrekening of the vereniging | BW 2:48, 2:49, 2:360; Besluit modellen jaarrekening | NT21 KVK entry point for organisaties-zonder-winststreven |
| Chart of accounts | RGS 3.9 workbook (`sbr-nt`, cache only) | the RGS Taxonomie maps no account to the KVK entry point, so that mapping is OpenCash's own |
| Herziening on fixed assets and investeringsdiensten | Uitvoeringsbeschikking OB 1968 art. 13 | none |
| Volunteer allowances | Wet LB 1964 art. 2 lid 6 and 7 | `sv-vrijwilligers*` pages |
| btw-id and ob-nummer | Verordening 904/2010 art. 31 (`eur-lex`); ODB GSP OB element 621088 and the modulus-11 rules 2082151 to 2082155 and 1029324 | `btw-id` page; VIES `POST /check-vat-number` (cache only) |
| Bank data and consent | AVG, PSD2 and its RTS (`eur-lex`); Wft art. 1:1, 2:3a, 2:3b | none |

Two findings from these sources that the code rests on:

- **Two numbers.** The btw-id (`NL`, 9 digits, `B`, 2 digits) is for
  invoices and VIES; the ob-nummer (fiscaal nummer or RSIN, then `B` and 2
  digits; GSP OB element 621088) is for the Belastingdienst. The GSP checks
  the RSIN with modulus 11 (weights 9 down to 2 on digits 1 to 8, the sum
  mod 11 equals digit 9). The `btw-id` page says nothing about a
  vereniging, so an ob-nummer that differs from the RSIN is a warning,
  never a refusal. No source gives a checksum for the btw-id.
- **Aangiftetijdvak.** The kalenderkwartaal, or the month when the
  inspecteur demands it or the ondernemer files monthly; boekjaarkwartalen
  with a boekjaar that is not the calendar year (Uitvoeringsregeling AWR
  1994 art. 25 lid 1 and 2). A yearly aangifte is only for natural persons
  (`btw-aangiftetijdvak`), never a vereniging. Payment is due within one
  month (AWR art. 19 lid 1).

RJ 640 and RJk C1 are not licensed (owner, 2026-12-14). They are not cited
by paragraph; the jaarrekening follows BW Boek 2 and the Belastingdienst
sources. The btw and vpb status these sources lead to is recorded in
`docs/ARCHITECTURE.md` 4.7.

## Owner decisions of 2026-12-14

1. **OpenCash reports and never files.** It produces the figures for the
   btw and vpb aangifte and the jaarrekening, with no Digipoort or SBR
   submission (ARCHITECTURE 6). The NT and the ODB packages give only the
   structure and rules of the reports; the ODB material for filing
   (response messages, examples, test facilities, dialogue models) is cache
   only.
2. **OpenCash serves verenigingen only.** BW Boek 2 Titel 6 (stichtingen)
   is in the vendored Boek 2, but no rule cites it. A vereniging without
   notarial statutes is still a rechtspersoon (BW 2:26 lid 2, 2:27 lid 1,
   2:30) and a lichaam for the tax (AWR art. 52 lid 2 sub a; Wet Vpb 1969
   art. 2 lid 1 sub e); registration is optional for one without full legal
   capacity (Handelsregisterwet 2007 art. 6 lid 2). Such a vereniging joins
   without the KvK check.

The Wwft binds those who keep books or prepare aangiftes for others
"zelfstandig ... beroeps- of bedrijfsmatig" (art. 1a lid 4 sub a and b). A
tool a vereniging uses for its own books does not fall under it.

## Open

- Whether the Wft copy stays. It was vendored for the PSD2 question only;
  bank data now comes by upload and later through Ponto Connect
  (ARCHITECTURE 5.2), and no decision drops or keeps it.
- Open upstream reports on the sources above: #92 and #525 (RGS), #94 and
  #336 (Belastingdienst), #93 (KVK).
