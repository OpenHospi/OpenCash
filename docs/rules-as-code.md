<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Rules as code: from vendored sources to generated rules

> **DRAFT PROPOSAL, pending owner decisions.** The first generator is built:
> `scripts/rules/btw-rubrieken.py` writes the OB aangifte rubrieken into
> `src/rules/btw_rubrieken.rs` and `resources/js/lib/btw-rubrieken.ts`. The
> open decisions are listed at the end. It records two owner decisions
> of 2026-12-14: OpenCash **reports** (the figures for the btw and vpb
> aangifte and the jaarrekening) and **never files** with the
> Belastingdienst; and OpenCash serves **verenigingen only**.

No specification governs this design: our own design. The rules it
generates each cite the law, publication or specification they come from.

## The idea

Every fiscal or legal rule OpenCash applies (a rate, a threshold, an
exemption, a period, a report line) is **data generated from a pinned
source**, never a constant typed from memory. The sources are vendored under
`docs/specs/` by `scripts/vendor/*.sh`, pinned in `docs/VERSIONS.md`, and
are the oracle the generator checks against:

1. A **rule spec** (hand-written, reviewed) states each rule: its value or
   logic, the tax years it applies to and its **citation** (corpus, pin,
   article or section, for example `BWBR0002629 2026-01-01_0 art. 25a lid 1`).
2. The **generator** reads the spec and the vendored source, finds the cited
   article in the pinned text, checks that the stated values occur in it
   (the oracle check: "€ 20.000" must appear in Wet OB art. 25a lid 1), and
   records a **fingerprint** (sha256 of the article's normalised text).
3. It emits Rust (rule tables and functions, each with a doc comment citing
   the article) that the application uses. A rule without a citation, or
   whose value the cited text does not contain, fails the build.

## Which source governs which rule

Precedence: law over the Belastingdienst's specifications over its guidance.
Guidance never overrides law; a disagreement is an issue to raise.

| Rule area | Governing source (corpus) | Supporting source |
|---|---|---|
| Who is ondernemer for the btw; tarieven; vrijstellingen (sport art. 11 lid 1 sub e, sociaal-cultureel sub f with Uitvoeringsbesluit art. 7, fondsenwerving sub v with Uitvoeringsbeschikking art. 7a) | Wet OB 1968 and its Uitvoeringsbesluit and Uitvoeringsbeschikking (`wetten-overheid`) | Belastingdienst pages `btw-*`, `sv-omzet-en-btw` |
| KOR (art. 25 and 25a Wet OB) | Wet OB | `btw-kor*` pages |
| Aangiftetijdvak (kwartaal, maand) | Uitvoeringsregeling AWR 1994 art. 25 (`wetten-overheid`), AWR art. 19 | `btw-aangiftetijdvak` page |
| OB aangifte rubrieken (1a to 5g) and their content rules | ODB gegevensspecificatie and Berichtpresentatie (`belastingdienst/odb/...`) | NT21 OB entry point (`sbr-nt`, cache only) |
| Vpb-plicht and vrijstelling of a vereniging | Wet Vpb 1969 art. 2 lid 1 sub e and lid 8, art. 6 (`wetten-overheid`) | `sv-winst-en-vpb`, `vpb-sv-*` pages |
| Vpb aangifte lines and rules | ODB VPB gegevensspecificatie incl. RegelSpraak and its parameters sheet (`belastingdienst/odb/...`) | NT21 VPB entry point |
| Administratie- and bewaarplicht (7 years; 9 years after the year of first use for data on onroerende zaken; the term starts when a record stops being current) | AWR art. 52 lid 4; BW 2:10 lid 3; Wet OB 1968 art. 34a (`wetten-overheid`) | `administratie-bewaren` page |
| Jaarrekening of the vereniging: balans and staat van baten en lasten to the ALV within six months; Titel 9 only when it runs an onderneming above the art. 2:360 lid 3 test | BW 2:48, 2:49, 2:360 (`wetten-overheid`); Besluit modellen jaarrekening | NT21 KVK entry point for organisaties-zonder-winststreven (RJ 640 and RJk C1 not licensed, not cited; owner 2026-12-14) |
| Chart of accounts: RGS codes, levels and entity filters | RGS 3.9 workbook (`sbr-nt`, cache only) | the mapping onto the NT entry points is in the RGS Taxonomie only (#72) |
| Herziening of btw on investeringsdiensten of € 30.000 or more, over the four following boekjaren, from 2026-01-01 | Uitvoeringsbeschikking OB 1968 art. 13 lid 1 onder c and lid 3 (`wetten-overheid`) | none |
| Rounding of the OB aangifte rubrieken (whole euros; omzetbelasting rounded down) | ODB gegevensspecificatie OB, rubrieken 1a and 1b (`belastingdienst/odb/...`) | `btw-aangifte-invullen` page |
| Volunteer allowances | Wet LB 1964 art. 2 lid 6 (the limits) and lid 7 (their yearly replacement) (`wetten-overheid`) | `sv-vrijwilligers*` pages |
| btw-id validation | Verordening 904/2010 art. 31 (`eur-lex`); VIES contract (`vies`, cache only) | `btw-id` page |
| Bank data, consent | AVG, PSD2 and its RTS (`eur-lex`); Wft art. 1:1, 2:3a, 2:3b (`wetten-overheid`) | — |

## Pin per tax year

- Rules are keyed by **tax year** (btw: the tijdvak's year; vpb: the
  boekjaar). Each tax year maps to the toestand of each act in force on its
  1 January (or on the date a mid-year change takes effect, which then
  splits the year).
- Today every act is pinned at its toestand in force on 2026-12-14, which
  serves tax year 2026; no 2027 toestand was consolidated yet. When the
  Belastingplan 2027 toestanden appear, they are **added as new rows**
  (`BWB BWBR0002629` for 2026 stays while 2026 aangiftes are still being
  prepared), not swapped in place. The same holds for ODB: OB aangifte 2026
  (NT20) and 2027 (NT21) are pinned side by side.
- A rule spec names the years it covers; the generator refuses a year with
  no pinned source.

## How a pin bump surfaces rule changes

1. A vendor script warns when a newer toestand or package exists; bumping
   is a deliberate change (`.claude/rules/vendored-inputs.md`).
2. After the bump the generator recomputes the fingerprint of every cited
   article. A rule whose article text changed **fails** until a person
   re-reads the article, confirms or changes the rule, and accepts the new
   fingerprint, in the same pull request.
3. For the ODB packages the generator diffs the gegevensspecificatie CSV
   (new, removed or changed elements and rules by identificatienummer) and
   the parameters sheet, and lists every report line that moved.
4. Guidance pages are pinned by sha256: any edit fails the vendor run and
   is read against this note before re-pinning.

## The btw status of a vereniging (owner question)

"Has a btw-nummer: yes or no" is not enough. The facts the vendored sources
give:

- **Ondernemer by fact, not by registration.** Wet OB art. 7 lid 1:
  "Ondernemer is ieder die een bedrijf zelfstandig uitoefent". A vereniging
  that regularly supplies goods or services for payment (contributie for
  trainingen, kantine, advertising boards) is usually ondernemer, profit
  motive or not (page `sv-omzet-en-btw`). It can owe btw before the
  Belastingdienst has registered it.
- **Ondernemer without aangifte.** The same page: no aangifte when all its
  activities are vrijgesteld, or when it uses the KOR.
- **KOR.** Wet OB art. 25a lid 1: an ondernemer in Nederland with a
  jaaromzet in Nederland of at most € 20.000 may opt for the vrijstelling.
  It stays registered but charges no btw, deducts none and files no
  periodic aangifte; it must leave at once when the € 20.000 is crossed in
  a year (page `btw-kor-meedoen`). Exempt turnover counts towards the limit
  only for the categories art. 25 lid 1 sub a lists.
- **Two numbers.** The btw-id (`NL` + 9 digits + `B` + 2 digits) is for
  invoices and customers; the ob-nummer (the fiscaal nummer, bsn or RSIN, then
  `B` and 2 digits; ODB gegevensspecificatie OB, element 621088) is for
  contact with the Belastingdienst (page `btw-id`). The page says the digits
  differ for a zzp'er and says nothing about a vereniging, so an ob-nummer
  that differs from the RSIN is a warning, never a refusal. VIES confirms a btw-id,
  never an ob-nummer. The ODB gegevensspecificatie checks the RSIN in the
  ob-nummer with a modulus-11 test (rules 2082151 to 2082155 and 1029324: weights 9 down
  to 2 on digits 1 to 8, and the sum mod 11 equals digit 9); no vendored source specifies a checksum
  for the btw-id itself, so OpenCash validates the format and asks VIES
  through the documented `POST /check-vat-number` (ARCHITECTURE 4.7).
- **Corrections.** A btw correction of € 1.000 or less goes into the next
  aangifte; a larger one is a suppletie for its own tijdvak, within 8 weeks
  after the mistake was found (Belastingdienst, "Btw-aangifte corrigeren",
  read 2026-12-15; AWR art. 10a lid 1). The page and the Uitvoeringsbesluit
  that names the cases are still to be vendored (#72).
- **Aangiftetijdvak.** Uitvoeringsregeling AWR 1994 art. 25 lid 1: the
  kalenderkwartaal, or the kalendermaand when the inspecteur demands it or
  the ondernemer files monthly; with a boekjaar that is not the calendar
  year, boekjaarkwartalen and -maanden (lid 2). A yearly aangifte is open only to natural
  persons and partnerships of natural persons (page `btw-aangiftetijdvak`),
  so never to a vereniging. Payment is due within one month after the
  tijdvak (AWR art. 19 lid 1).
- **Vpb is separate.** Wet Vpb art. 2 lid 8: a vereniging is liable only
  "voor zover zij een onderneming drijven"; art. 6 lid 1 exempts it when the
  profit is at most € 15.000 in the year, or € 75.000 over that year and the
  four before; it must still file when invited (page `sv-winst-en-vpb`).
  Ondernemer for the btw and liable for the vpb are two different tests.

Proposed model (for the owner to confirm): a dated **btw status** per
vereniging, one of `geen ondernemer`, `ondernemer, alleen vrijgesteld`,
`ondernemer, KOR`, `ondernemer, aangifte per kwartaal`, `ondernemer,
aangifte per maand`; with its btw-id and ob-nummer when registered; and a
separate dated **vpb status** (`niet belastingplichtig`, `vrijgesteld
art. 6`, `belastingplichtig`, `uitgenodigd`). OpenCash then warns when the
bookkeeping contradicts the status (turnover near € 20.000 under KOR,
taxed activity while `geen ondernemer`).

## Verenigingen without notarial statutes

- A vereniging is formed by a meerzijdige rechtshandeling (BW 2:26 lid 2);
  the notarial deed is optional (2:27 lid 1 "Wordt een vereniging opgericht
  bij een notariële akte"). Without one it is still a vereniging and a
  rechtspersoon, with beperkte rechtsbevoegdheid: it cannot acquire
  registergoederen or inherit (2:30 lid 1), and its bestuurders are jointly
  and severally liable beside it (2:30 lid 2).
- The Handelsregisterwet obliges registration of a "vereniging met
  volledige rechtsbevoegdheid" (art. 6 lid 1 sub b); "Een vereniging zonder
  volledige rechtsbevoegdheid kan worden ingeschreven" (art. 6 lid 2).
  Registration limits the bestuurders' liability to the case where the
  creditor shows the vereniging will not pay (BW 2:30 lid 4). But any
  vereniging that runs an onderneming must have that onderneming registered
  (Handelsregisterwet art. 5 sub a).
- Fiscally it is a lichaam like any other (AWR art. 52 lid 2 sub a; Wet Vpb
  art. 2 lid 1 sub e). So an unregistered informal vereniging can lawfully
  exist and can owe btw or vpb; it has no KvK number. OpenCash accepts
  it without the KvK check; at sign-up "geen KvK-nummer" is an explicit
  choice (owner, 2026-12-14).

## Out of scope by decision

- **Filing**: no Digipoort or SBR submission. The NT and the ODB packages
  are used only for the structure and rules of the reports; the
  filing-only ODB material (response message, examples, test facilities,
  dialogue models) is cache only.
- **Stichtingen**: BW Boek 2 Titel 6 is in the vendored Boek 2 (one BWB
  text) but no rule cites it.
- **Wwft**: it binds belastingadviseurs, external accountants and those
  who do comparable work "zelfstandig ... beroeps- of bedrijfsmatig"
  (art. 1a lid 4 sub a and b). A tool the vereniging uses for its own books
  does not; it is not vendored. It would apply if OpenCash ever keeps books
  or prepares aangiftes for verenigingen as a service.

## Owner decisions

1. Verenigingen without notarial statutes and without a KvK number may join,
   without the KvK check (owner, 2026-12-14).
2. The btw status is one optional question at sign-up (Ja / Nee / Weet ik
   niet), changed later in settings with an effective date (owner,
   2026-12-14). The ob-nummer and the btw-id are optional and live in the
   settings (owner, 2026-12-15).
3. Bank data comes in by manual upload of bank statement files first; the
   PSD2 connection is future work (owner, 2026-12-14). Who provides it, and
   so whether the Wft copy stays, is decided then.
4. RJ 640 and RJk C1 are not licensed (owner, 2026-12-14). They stay
   withheld and are not cited by paragraph; the jaarrekening follows BW
   Boek 2 and the Belastingdienst sources.
5. The EUR-Lex legal notice and the VIES disclaimer are not checked further
   (owner, 2026-12-14). EUR-Lex stays vendored under Decision 2011/833/EU;
   VIES stays cache only.
6. Loonheffingen, kansspelbelasting and ANBI are out of scope (owner,
   2026-12-14).
