#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# shellcheck disable=SC2154 # the corpus_* variables are set by scripts/vendor/lib/corpus.sh
# scripts/vendor/cached-pages.sh
#
# Fetches the web pages and documents the design cites whose terms grant no
# reuse, or state none, into the git-ignored .vendor-cache/<tree>/, CACHE
# ONLY. Each tree commits only docs/specs/<tree>/PROVENANCE.md:
#
#   fido-ctap              FIDO Client to Authenticator Protocol 2.2
#   privacy-guidance       the AP DPIA list, WP248 rev.01, EDPB 07/2020
#   congressus-kennisbank  the Congressus help articles docs/ARCHITECTURE.md
#                          cites by number
#   processor-terms        the processing terms of Hetzner, Sentry and
#                          Google that the verwerkersovereenkomst rests on
#   case-law               the two judgments docs/ARCHITECTURE.md cites
#
# Every file is pinned below by URL and sha256, and each tree by the digest
# its row of docs/VERSIONS.md records. These sites put a fresh nonce or
# Cloudflare token in every response and shuffle attributes in their
# markup, so the pin of an HTML page hashes its text: scripts, styles,
# comments and tags removed, a <time> reduced to its datetime, whitespace
# collapsed (text_of). A PDF or XML file is pinned on its bytes. The cache
# holds every file as served.
#
# Usage:
#   scripts/vendor/cached-pages.sh          fetch every tree and stamp
#   scripts/vendor/cached-pages.sh --check  fetch nothing; check each
#                                           PROVENANCE.md against its row,
#                                           that no copy is committed, and
#                                           each cache (when present)
#
# Requires: curl, shasum, awk, perl.
#
# No specification governs this file: our own design (the cache mode of
# .claude/rules/vendored-inputs.md).

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$root"

# shellcheck source=scripts/vendor/lib/corpus.sh
# shellcheck disable=SC1091 # shellcheck is not run with -x; the library is checked on its own
. "$root/scripts/vendor/lib/corpus.sh"

trees=(fido-ctap privacy-guidance congressus-kennisbank processor-terms case-law)

# The docs/VERSIONS.md row that pins tree $1.
row_of() {
  case "$1" in
    fido-ctap) echo "FIDO CTAP 2.2 document" ;;
    privacy-guidance) echo "Privacy guidance documents" ;;
    congressus-kennisbank) echo "Congressus kennisbank articles" ;;
    processor-terms) echo "Processor terms" ;;
    case-law) echo "Case law documents" ;;
    *) die "no tree $1" ;;
  esac
}

# One line per file: `tree path sha256 url`.
file_list() {
  cat << 'FILES'
fido-ctap fido-client-to-authenticator-protocol-v2.2-ps-20250714.html a2b6fa12ca870097aad2e396200ec507825fed67b7e3ed6ea70537ab9a14bb79 https://fidoalliance.org/specs/fido-v2.2-ps-20250714/fido-client-to-authenticator-protocol-v2.2-ps-20250714.html
privacy-guidance ap/stcrt-2019-64418.xml fad0fa73d3ecf05624e835aa873838b53a6435f0bac63f3f4083999271eea482 https://zoek.officielebekendmakingen.nl/stcrt-2019-64418.xml
privacy-guidance ap/stcrt-2019-64418.pdf 7003538e9c53589ca1a1443edc2de98e4d31c70effa5212a6dfbcdc515928c4b https://zoek.officielebekendmakingen.nl/stcrt-2019-64418.pdf
privacy-guidance article29/wp248rev.01.pdf 4de1ee2df6bbe9517847b45ba8b0657e7de4c1bd796f107d940df255ca6ded67 https://ec.europa.eu/newsroom/article29/redirection/document/47711
privacy-guidance edpb/EDPB_guidelines_202007_controllerprocessor_final_en.pdf f47d0428ebfab4e4767495bd87e11cbd370439105f35baf710fe9fb31a043e22 https://www.edpb.europa.eu/system/files/2023-10/EDPB_guidelines_202007_controllerprocessor_final_en.pdf
congressus-kennisbank 1163422.html 18ab1abda559744af45b8dcb276bf80f9bbd0644e2b38e87463d3cdf9304ba15 https://support.congressus.nl/nl/articles/1163422-authenticatie-in-twee-stappen-instellen
congressus-kennisbank 2579968.html 2ebf84cde611f4082ab41b2d603460b8da33de89b3b8cb33493e5487a5609776 https://support.congressus.nl/nl/articles/2579968-oauth2-app-toevoegen
congressus-kennisbank 2637210.html 99d51913d457668ef7abb3dd9275bd1999b3796e89995d9083eca0ff75f4f3b1 https://support.congressus.nl/nl/articles/2637210-welke-scopes-zijn-er-beschikbaar
congressus-kennisbank 2743284.html 68915ef3d04005680c0c0af4ebe5d3c4f33b0377702691a42f34ca0ec000258d https://support.congressus.nl/nl/articles/2743284-hoe-verloopt-inloggen-met-congressus
congressus-kennisbank 2781242.html 3e95eb44ab0a75dd579f960a643dc61ddbfeae9f5f5c5f0585397b85b4ed651d https://support.congressus.nl/nl/articles/2781242-toegang-tot-de-congressus-api
congressus-kennisbank 4449174.html 9bbd0c29e63aa6c7349188b8c96bdc875d9eb2f839d53342cd82c41b96940621 https://support.congressus.nl/nl/articles/4449174-sepa-machtiging-toevoegen-en-of-iban-met-incasso-machtiging-wijzigen
congressus-kennisbank 9665410.html 7e03ec115029d9d71d64b51e3dc1aee63a83d4e83a7c980be291b2b33c1becf8 https://support.congressus.nl/nl/articles/9665410-betalingen-ontvangen-en-verwerken
congressus-kennisbank 18356268.html 89d39ef841cb8fb87ac992243b0ed75c35f92ef6f64ae417bfee662e40ebe9d8 https://support.congressus.nl/nl/articles/18356268-inloggen-met-congressus-via-openid-connect
congressus-kennisbank discovery/www.histos.nl.json 2b15abaf1c2c991e41d45a78016a84f01042686bd5c15a5eef124c397cdee539 https://www.histos.nl/.well-known/openid-configuration
processor-terms hetzner/DPA_en.pdf c296623216f708fbd59a3adbcb2064618d9acc6953fa52750ae09a65f1999b13 https://www.hetzner.com/AV/DPA_en.pdf
processor-terms hetzner/TOM_en.pdf 909c29526f544131bf6c3bb4a9dbba084ab091adfb4783c420fba5b483e50d0b https://www.hetzner.com/AV/TOM_en.pdf
processor-terms hetzner/subcontractors.pdf c9b57ad50cd2bbb1d9023247b3462c0a43aed0c2d02d50090aa1b38f18a2f81c https://www.hetzner.com/AV/subcontractors.pdf
processor-terms hetzner/data-protection-at-hetzner.html 0369ce664a52a36e301ffe6ceb214c53f3e68ce630de6cadfba1947c6eaaa297 https://docs.hetzner.com/general/company-and-policy/data-protection-at-hetzner/
processor-terms hetzner/cloud-servers-faq.html 69aa4026cf312d4734c8e3dabd77f720874df6125a5bd376dda057bf73b354c5 https://docs.hetzner.com/cloud/servers/faq/
processor-terms sentry/dpa.html 4d6ad1c7a39bf128c01ae1d5d412dcd1bf5df9f63cc7080e3c626668c7e633fe https://sentry.io/legal/dpa/
processor-terms sentry/subprocessors.html 43c0b56165f495588ec1f83eb58452a262f495233fed55274cd4b85d2e6f2284 https://sentry.io/legal/subprocessors/
processor-terms sentry/data-storage-location.html a1748d91c57a6aca2dc67143ef2be1ee0588c0d10cf4196ada61785982e9deb5 https://docs.sentry.io/organization/data-storage-location/
processor-terms google/data-processing-addendum.html d6cbcf351b1792d1d5c9a70c4c27a6738d1315fe3dac13cef24be4f0a8c5d0c7 https://cloud.google.com/terms/data-processing-addendum/
processor-terms google/choose-a-geographic-location-for-your-data.html 2011b815b89403ef1f1a06eb2fbbe1e662cae8560249931459039ad039b5867e https://knowledge.workspace.google.com/admin/compliance/choose-a-geographic-location-for-your-data
processor-terms google/route-outgoing-smtp-relay-messages-through-google.html 9c48ae9e42ae796ec358d725b3e808dc470d3d83aaf942d25e8a2773cd72b2b6 https://knowledge.workspace.google.com/admin/gmail/advanced/route-outgoing-smtp-relay-messages-through-google
case-law rechtspraak/ECLI_NL_RBOVE_2017_417.xml c267f6dfc00ad365587ff86ec874cdef1b4ef904405f03eea5e0a64373966bca https://data.rechtspraak.nl/uitspraken/content?id=ECLI:NL:RBOVE:2017:417
case-law curia/62020CJ0037.nl.xhtml d34a7e593912f2d513101967c1fd1374705329a9314f568b99c2f0dd3b468f34 https://publications.europa.eu/resource/cellar/a0a0b6de-6a48-11ed-b14f-01aa75ed71a1.0020.05/DOC_1
FILES
}

# The text of the HTML page $1, the part of it that stays the same between
# two fetches. A <time> element becomes its datetime attribute, because its
# text can be relative ("Meer dan 3 weken geleden bijgewerkt") and changes
# with the day of the fetch.
text_of() {
  perl -0777 -pe 's/<(script|style|noscript)\b.*?<\/\1\s*>//gis; s/<!--.*?-->//gs; s/<time\b[^>]*?\bdatetime="([^"]*)"[^>]*>.*?<\/time\s*>/ $1 /gis; s/<[^>]*>/ /gs; s/\s+/ /g' "$1"
}

# The pin of file $1: the sha256 of its text for an HTML page, of its bytes
# otherwise.
pin_of() {
  case "$1" in
    *.html) text_of "$1" | shasum -a 256 | cut -d' ' -f1 ;;
    *) corpus_sha256 "$1" ;;
  esac
}

# The digest of the cache tree $1: corpus_tree_digest over the pins, so it
# holds as long as every file keeps its pin.
pins_digest() {
  local tree="$1" path
  (
    cd "$tree" || exit 1
    find . -type f -print0 | LC_ALL=C sort -z |
      while IFS= read -r -d '' path; do
        printf '%s  %s\n' "$(pin_of "$path")" "$path"
      done | shasum -a 256 | cut -d' ' -f1
  )
}

check() {
  local tree dest want recorded stray
  for tree in "${trees[@]}"; do
    dest="docs/specs/$tree"
    corpus_check_provenance "$dest"
    want="$(corpus_pin_sha256 "$(corpus_pin_cell "$(row_of "$tree")")")"
    corpus_check_pin "$dest/PROVENANCE.md" Mode "cache"
    recorded="$(corpus_provenance_digest "$dest/PROVENANCE.md" "Cache tree digest")"
    [[ "$recorded" = "$want" ]] ||
      corpus_fail "$dest/PROVENANCE.md records cache tree digest '${recorded:-nothing}', $corpus_matrix pins $want"
    stray="$(find "$dest" -mindepth 1 ! -name PROVENANCE.md | head -n1)"
    [[ -z "$stray" ]] || corpus_fail "$stray is committed, but $tree is cache only: no copy may enter the tree"
    if [[ -d ".vendor-cache/$tree" ]]; then
      [[ "$(pins_digest ".vendor-cache/$tree")" = "$want" ]] ||
        corpus_fail ".vendor-cache/$tree no longer hashes to $want; re-run the script"
    else
      say "note: .vendor-cache/$tree is absent (git-ignored); checked the provenance only"
    fi
  done
}

# What PROVENANCE.md says of tree $1: its title, source, status and licence.
about() {
  case "$1" in
    fido-ctap)
      cat << 'ABOUT'
# Provenance: FIDO Client to Authenticator Protocol v2.2 (cache only)

- Source: FIDO Alliance, "Client to Authenticator Protocol (CTAP)",
  Proposed Standard of 14 July 2025, the edition RFC 9864 and the W3C
  WebAuthn Level 3 Recommendation (`docs/specs/web-standards/`) cite
- What it is read for: the authenticator side of a passkey sign-in
  (`docs/ARCHITECTURE.md` 4.4); WebAuthn decides what OpenCash checks
- Licence: "Copyright © 2025 FIDO Alliance. All Rights Reserved." No
  reuse is granted, so it is cache only.
ABOUT
      ;;
    privacy-guidance)
      cat << 'ABOUT'
# Provenance: DPIA and processor guidance (cache only)

- Sources: the Autoriteit Persoonsgegevens' list of processing that always
  needs a DPIA, "Besluit inzake lijst van verwerkingen van persoonsgegevens
  waarvoor een gegevensbeschermingseffectbeoordeling (DPIA) verplicht is",
  Stcrt. 2019, 64418 (XML and PDF); Article 29 Working Party, "Guidelines on
  Data Protection Impact Assessment (DPIA)", WP248 rev.01 (4 October 2017),
  endorsed by the EDPB; EDPB Guidelines 07/2020 on the concepts of
  controller and processor in the GDPR, version 2.1 (7 July 2021)
- What it is read for: `docs/ARCHITECTURE.md` 4.11 (para. 149 of 07/2020 on
  a request to delete early) and 4.13 (the model DPIA, the WP248 criteria)
- Licence: WP248 and 07/2020 state none, so they are cache only. The AP
  list is a besluit published in the Staatscourant, free of copyright under
  Auteurswet art. 11; it is kept in this cache with the guidance it is read
  with.
ABOUT
      ;;
    congressus-kennisbank)
      cat << 'ABOUT'
# Provenance: Congressus kennisbank articles (cache only)

- Source: the Congressus help centre, <https://support.congressus.nl/nl/>,
  the articles `docs/ARCHITECTURE.md` 4.4, 4.5 and question 11 cite as
  "kennisbank <number>": sign-in with OpenID Connect, the OAuth2 app, the
  scopes, `acr` and `amr`, two-step verification, API keys, SEPA mandates
  and payments; and one Congressus discovery document, of a vereniging
  website that serves it publicly, for the endpoints, the scopes and the
  algorithms a Congressus issuer announces (`docs/ARCHITECTURE.md` 4.4,
  #45)
- Licence: none stated on the articles; Congressus's terms reserve all
  rights (`docs/specs/congressus-api/PROVENANCE.md`), so they are cache
  only. An article has no version, so its pin is the hash of its text
  on the fetch date; the discovery document is pinned on its bytes.
ABOUT
      ;;
    processor-terms)
      cat << 'ABOUT'
# Provenance: the terms of OpenCash's processors (cache only)

- Sources: Hetzner Online GmbH's data processing agreement (`DPA_en.pdf`),
  its technical and organisational measures and its list of
  subcontractors, with the data-protection and cloud FAQ pages of
  docs.hetzner.com; Sentry's Data Processing Addendum 5.1.0 (May 29,
  2024), its Subprocessors 2.3.0 (June 1, 2026) and the data storage
  location page; Google Cloud's Data Processing Addendum, which covers
  Google Workspace, and the two Workspace admin help pages
  `docs/ARCHITECTURE.md` 4.13 cites (data regions, SMTP relay)
- What it is read for: the sub-processors of the verwerkersovereenkomst
  (`docs/legal/verwerkersovereenkomst.md`, `docs/ARCHITECTURE.md` 4.13)
  and the hosting design (`docs/research/hosting.md`)
- Licence: the Hetzner and Sentry pages state "All Rights Reserved" or
  nothing, and Google's addendum states nothing, so they are cache only.
  The two Workspace help pages are CC BY 4.0 by their footer; they are
  kept in this cache with the terms they are read with.
ABOUT
      ;;
    case-law)
      cat << 'ABOUT'
# Provenance: case law the design cites (cache only)

- Sources: Rechtbank Overijssel 1 February 2017, ECLI:NL:RBOVE:2017:417,
  the open-data XML of data.rechtspraak.nl (an online service as a
  provider of a communication service, Sv 138g; `docs/ARCHITECTURE.md`
  4.14); Court of Justice of the EU 22 November 2022, joined cases C-37/20
  and C-601/20 (CELEX 62020CJ0037), the Dutch XHTML in Cellar (public
  access to the UBO register; `docs/ARCHITECTURE.md` 4.9)
- Licence: a Dutch judgment is free of copyright (Auteurswet art. 11,
  "rechterlijke uitspraken"); the Court's judgment states no terms in the
  file. Both are kept in this cache with the other cited documents.
ABOUT
      ;;
  esac
}

fetch() {
  local tree path want url got dest digest row
  for tree in "${trees[@]}"; do
    mkdir -p "$tmp/$tree"
    : > "$tmp/$tree.md"
  done
  while read -r tree path want url; do
    mkdir -p "$tmp/$tree/$(dirname "$path")"
    say "$url"
    corpus_download "$url" "$tmp/$tree/$path" || die "download of $url failed"
    got="$(pin_of "$tmp/$tree/$path")"
    [[ "$got" = "$want" ]] ||
      die "$tree/$path pins to $got, the script records $want; the page changed, read it against its citations and re-pin"
    # shellcheck disable=SC2016 # the backticks are Markdown, not a command
    printf -- '- `%s` pin `%s` (%s bytes as served)\n  <%s>\n' \
      "$path" "$got" "$(wc -c < "$tmp/$tree/$path" | tr -d '[:space:]')" "$url" >> "$tmp/$tree.md"
  done <<< "$(file_list)"

  for tree in "${trees[@]}"; do
    row="$(row_of "$tree")"
    digest="$(pins_digest "$tmp/$tree")"
    want="$(corpus_pin_sha256 "$(corpus_pin_cell "$row")")"
    [[ "$digest" = "$want" ]] || die "$tree hashes to $digest, the '$row' row pins $want; move the row with the file pins"
    rm -rf ".vendor-cache/${tree:?}"
    mkdir -p .vendor-cache
    mv "$tmp/$tree" ".vendor-cache/$tree"
    dest="docs/specs/$tree"
    rm -rf "$dest"
    mkdir -p "$dest"
    {
      cat << 'PROV'
<!-- This file describes third-party material held cache only; no copy of
     it is committed, and it keeps its upstream terms. -->

PROV
      about "$tree"
      cat << PROV
- Fetched: $fetched by \`scripts/vendor/cached-pages.sh\` into the
  git-ignored \`.vendor-cache/$tree/\`. **No copy may be committed**:
  \`scripts/checks/versions.sh\` fails when one reaches this directory.
- Mode: cache
- Cache tree digest: \`$digest\`
  (the "$row" row; sha256 over the sorted \`pin  path\` listing)

## Files

The pin of an HTML page is the sha256 of its text (scripts, styles,
comments and tags removed, a <time> reduced to its datetime, whitespace
collapsed), because the page carries a fresh nonce on every fetch and may
date itself relative to the day of the fetch; the pin of a PDF or XML file
is the sha256 of its bytes.

PROV
      cat "$tmp/$tree.md"
      cat << PROV

## Refresh

1. Run \`scripts/vendor/cached-pages.sh\`; a changed file fails with its
   name. Read the change against the citations, then move its pin in the
   script and the digest of the "$row" row.
2. Run \`scripts/checks/versions.sh\`.
PROV
    } > "$dest/PROVENANCE.md"
    say "$tree: $(corpus_file_count ".vendor-cache/$tree") files cached, digest $digest"
  done
}

case "${1:-}" in
  --check)
    corpus_require shasum awk
    check
    corpus_check_done "${trees[*]} (cache only) at the digests $corpus_matrix pins"
    exit 0
    ;;
  "") ;;
  *) die "usage: scripts/vendor/cached-pages.sh [--check]" ;;
esac

corpus_require curl shasum awk perl

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
fetched="$(corpus_fetched)"

fetch
