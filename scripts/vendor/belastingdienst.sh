#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: AGPL-3.0-only
# shellcheck disable=SC2154 # the corpus_* variables are set by scripts/vendor/lib/corpus.sh
# scripts/vendor/belastingdienst.sh
#
# Vendors the Belastingdienst sources into docs/specs/belastingdienst/:
#
#   pages/  the guidance pages of belastingdienst.nl listed below (btw and
#           vpb for stichtingen and verenigingen, tarieven, vrijstellingen,
#           KOR, aangiftetijdvak, btw-id and ob-nummer, bewaarplicht, ANBI),
#           each pinned here by URL and sha256 and, as a set, by the tree
#           digest of the "Belastingdienst guidance pages" row of
#           docs/VERSIONS.md. A page has no dated URL, so the sha256 is the
#           pin: an edited page fails the run and is read before re-pinning.
#   odb/    for every `Belastingdienst ODB ...` row, the versioned
#           documentation package of Ondersteuning Digitaal Berichtenverkeer
#           (odb.belastingdienst.nl) for one aangifte stream: the ZIP, pinned
#           by URL and sha256, is cached in .vendor-cache/belastingdienst/
#           and only its machine-readable, image-free members that define
#           the aangifte's rubrieken and rules (gegevensspecificaties incl.
#           RegelSpraak, XBRL Formula, mappings, parameters: xml, csv, xlsx,
#           html, xbrl) are committed, byte for byte as the ZIP holds them.
#           OpenCash reports and never files, so the Digipoort-only members
#           (the response message XSD, example messages, test facilities,
#           dialogue models) stay cache only.
#
# Both sites put their text under CC0 but except images; the HTML pages
# reference images without embedding them, while the PDFs in the ZIPs embed
# them, so PDFs and nested ZIPs stay cache only. See PROVENANCE.md.
#
# Usage:
#   scripts/vendor/belastingdienst.sh          fetch, cache and stamp
#   scripts/vendor/belastingdienst.sh --check  fetch nothing; hash the
#                                              vendored pages and members
#
# Requires: curl, shasum, awk, unzip.
#
# No specification governs this file: our own design (the vendoring and
# cache rules of .claude/rules/vendored-inputs.md).

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$root"

# shellcheck source=scripts/vendor/lib/corpus.sh
# shellcheck disable=SC1091 # shellcheck is not run with -x; the library is checked on its own
. "$root/scripts/vendor/lib/corpus.sh"

dest="docs/specs/belastingdienst"
cache=".vendor-cache/belastingdienst"
pages_item="Belastingdienst guidance pages"
odb_prefix="Belastingdienst ODB "
# The members of an ODB package that are committed; everything else is cache
# only. The filing-only members are left out (OpenCash never files).
member_pattern='\.(xml|csv|xlsx|html|xbrl)$'
filing_only='^(Dialoogmodel|Testvoorzieningen|Known errors)/|Responsemessage|Voorbeeldberichten'

# The pages, one per line: `name sha256 url` (the URL after redirects).
page_list() {
  cat << 'PAGES'
copyright 3f429b0f777ac891fbecb6baab336e5f1079b53a243358fcb7541ed0a63a7f17 https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/niet_in_enig_menu/prive/copyright
sv-index 9a32786b88061c8a1abeddbc3590ea95d7776c5a04e3e3530a6517b9809be5bd https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/bijzondere_regelingen/stichtingen_en_verenigingen/stichtingen_en_verenigingen
sv-belastingplicht 643e84e199568ae6eaf6005fbe7c9f7463b3a1c49386cfb28275702d618d3f8b https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/bijzondere_regelingen/stichtingen_en_verenigingen/belastingplicht/
sv-omzet-en-btw d435a090e7c383489f5629030b74abe790b24e79d3e02fe2f4dc20cebd8df020 https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/bijzondere_regelingen/stichtingen_en_verenigingen/omzet-en-btw/
sv-winst-en-vpb 143859e70c20b5024ba40fc27e2820d741b3761a8b3b7dae440655d91ba535bd https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/bijzondere_regelingen/stichtingen_en_verenigingen/winst-en-vennootschapsbelasting/
sv-vrijwilligers 449c2f0ff729a45e5d86c7d4d5f6f9ed35d945a077c44a7aef958ea58a0e15eb https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/bijzondere_regelingen/stichtingen_en_verenigingen/vrijwilligers-personeel-en-loonheffingen/
sv-vrijwilligersregeling 2c913b88fbf67e1eb4e410b726b9a8633993cf53539ed1e38650ab77bdfb30ce https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/bijzondere_regelingen/stichtingen_en_verenigingen/vrijwilligers-personeel-en-loonheffingen/vrijwilligersregeling
sv-giften 749a4fb41866fb9521f8e119d892c63b72b5a1c93a159e6ec39b001025054912 https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/bijzondere_regelingen/stichtingen_en_verenigingen/giften-en-erfenissen/
sv-als-er-iets-verandert eefb93661b67d344ae90d80c102959f6bc9e855cc1873b80fc9d32fb08b12c70 https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/bijzondere_regelingen/stichtingen_en_verenigingen/als-er-iets-verandert/
sv-check afd59ef418770d2314832bb79f0235f5a3f31dc396c1e4aa398a2d692980f1ce https://www.belastingdienst.nl/wps/wcm/connect/nl/btw/content/hulpmiddel-check-voor-stichtingen-en-verenigingen
vpb-belastingplicht 1bfb2d1fc319ada797c7645b33d30d4e30edb3db66958310d9812710132c4028 https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/winst/vennootschapsbelasting/belastingplicht_en_aangifte/
vpb-sv-wanneer-aangifte 8a891c7d76634e845e5303e1ef5c54848e2d9232dbf727cdd56fcd1749b44474 https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/winst/vennootschapsbelasting/belastingplicht_en_aangifte/wanneer_moet_een_stichting_vereniging_of_vergelijkbare_organisatie_aangifte_doen/wanneer_aangifte_vpb_doen
vpb-sv-vrijstelling 671dace689dc24acf5ea7928289b8cd26261a845992f3916e78c2f77ff871168 https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/winst/vennootschapsbelasting/belastingplicht_en_aangifte/wanneer_moet_een_stichting_vereniging_of_vergelijkbare_organisatie_aangifte_doen/vrijstelling
btw-berekenen 6efbeb312bee4b8621a3f9ae7af1abbd9f812e82055a6a4fe545be8d80674cbd https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/btw_berekenen_aan_uw_klanten/btw_berekenen_aan_uw_klanten
btw-tarief-diensten-9 7ec996cce1c7f883cffff2c2bbe9a8d3dba1fd6cf843a1079e013665bcd5597f https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/tarieven_en_vrijstellingen/diensten_9_btw/diensten_met_9_btw
btw-tarief-goederen-9 996957c510b191018b55b2b21064d308e2e3aeea2335b958cff854eb5a9a0041 https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/tarieven_en_vrijstellingen/goederen_9_btw/goederen_met_9_btw
btw-vrijstellingen c1e5c324d49469ae17df70b3d2007def56911d34d3ba2bf0871c0baddf3abe2d https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/tarieven_en_vrijstellingen/vrijstellingen/vrijstellingen
btw-vrijstelling-sport addd8c5cf31352c816b41b38879e457ac53dcdbdc2fb2679ab7bbbc44583c5f4 https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/tarieven_en_vrijstellingen/vrijstellingen/sportorganisaties/vrijstelling_voor_sportorganisaties_en_sportclubs
btw-vrijstelling-fondsenwerving 3c5215973224ca60eb519e1b0f7412c9bda566984931589532e9a73a3695e7be https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/tarieven_en_vrijstellingen/vrijstellingen/fondsenwervende_activiteiten/vrijstelling_voor_fondsenwervende_activiteiten
btw-vrijstelling-kantines a3db9746dd661d842b038d91ef79ceb9bc06ead56aa4d240bbca6ffdb3f958f6 https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/tarieven_en_vrijstellingen/vrijstellingen/vrijstelling_voor_levering_eten_en_drinken_in_kantines_van_verenigingen_scholen_en_instellingen
btw-vrijstelling-sociaal-cultureel 490411d779f5a5baa29c72e4a007da58671fc05e2b7405b440b921727782e45f https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/tarieven_en_vrijstellingen/vrijstellingen/sociaal_culturele_instellingen/vrijstelling_voor_sociaal_culturele_instellingen
btw-vrijstelling-kansspelen 41cf07915a0093a5c24ad7d2b6bdcb5441a2b28a5f4e89347b8cefad3f004da1 https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/tarieven_en_vrijstellingen/vrijstellingen/vrijstelling_voor_kansspelen
btw-kor 823e1ecc8d50e546abd969a7ac50b52c804a907c10a23a86d8a42518701f8fe3 https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/hoe_werkt_de_btw/kleineondernemersregeling/kleineondernemersregeling
btw-kor-voorwaarden 2b0b558b28b800ed09464a39125ebc2df1b5bb453f25ee8035f33f4846b155e0 https://www.belastingdienst.nl/wps/wcm/connect/nl/btw/content/kor-voorwaarden
btw-kor-meedoen dcce0cc21abab68ae6bc26026df829fca62f3806bdc505b794f5ae73e5370c89 https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/hoe_werkt_de_btw/kleineondernemersregeling/wat-betekent-meedoen-met-de-kleineondernemersregeling/wat-betekent-meedoen-met-de-kleineondernemersregeling
btw-aangiftetijdvak 9a4b3b360f16edc6754ab6f6c94205c5b4f01ff65bbe1c4ae0a3748609c24113 https://www.belastingdienst.nl/wps/wcm/connect/nl/btw/content/wijziging-aangiftetijdvak-btw
btw-altijd-aangifte 89d91636478650e2cd4e5324b244f230fb59bad33e9d983584da9605c98bc309 https://www.belastingdienst.nl/wps/wcm/connect/nl/btw/content/moet-ik-altijd-btw-aangifte-doen
btw-aangifte-invullen f4fc58ce8ce9a0a8925ab39d75b7e343a6bc0799dfb6236f817dd2fb987c5808 https://www.belastingdienst.nl/wps/wcm/connect/nl/btw/content/ik-moet-btw-aangifte-doen-hoe-vul-ik-die-in
btw-uiterste-data 0d93c611a6dc883dd4f00982f2ccadbe0b18a423aba75fd7cec27cc3213f0bb8 https://www.belastingdienst.nl/wps/wcm/connect/nl/btw/content/uiterste-aangifte-en-betaaldatums
btw-id 7f08510e7d89711e1ef6d1e41468c619ce013ec3ca0d566a361522b9a22ae10e https://www.belastingdienst.nl/wps/wcm/connect/nl/btw/content/btw-identificatienummer-en-omzetbelastingnummer
administratie-bewaren cb58e3f3bb3d01bf8a6f59fe2e246f8ad37ae9c68d5c23158e30912336a5ebc0 https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/ondernemen/administratie/hoelang-moet-u-gegevens-bewaren
administratie-opzetten d592f1dd9c0ac3b302dc7d4d912739356466cbae5ed762a24e1dca672de86003 https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/ondernemen/administratie/een_administratie_opzetten
anbi-voorwaarden cf5127eb0f508aa0c14a8d35bfb93a44c5c3b30172adb68bc7fa2bbdaf4ff3b1 https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/bijzondere_regelingen/goede_doelen/algemeen_nut_beogende_instellingen/aan_welke_voorwaarden_moet_een_anbi_voldoen/
odb-copyright 41dd219a1389ed0805b162ce9ab59fdf40b659b3379fb85613351c2496136208 https://odb.belastingdienst.nl/copyright/
PAGES
}

# One line per pinned ODB package: `base url sha256`.
odb_pins() {
  local item pin url sha base
  while IFS= read -r item; do
    pin="$(corpus_pin_cell "$item")"
    url="$(awk '{ print $1; exit }' <<< "$pin")"
    grep -qE '^https://odb\.belastingdienst\.nl/wp-content/uploads/[0-9]{4}/[0-9]{2}/[^/]+-v[0-9]+\.zip$' <<< "$url" ||
      die "the '$item' row names no versioned ODB package URL: '$url'"
    sha="$(corpus_pin_sha256 "$pin")"
    base="${url##*/}"
    printf '%s %s %s\n' "${base%.zip}" "$url" "$sha"
  done < <(corpus_pin_items "$odb_prefix")
}

check() {
  local name want url got path base listed pages
  corpus_check_provenance "$dest"
  pages="$(page_list)"
  while read -r name want url; do
    if [[ -f "$dest/pages/$name.html" ]]; then
      got="$(corpus_sha256 "$dest/pages/$name.html")"
      [[ "$got" = "$want" ]] || corpus_fail "$dest/pages/$name.html hashes to $got, the script pins $want"
    else
      corpus_fail "$dest/pages/$name.html is missing"
    fi
  done <<< "$pages"
  for path in "$dest"/pages/*; do
    name="${path##*/}"
    grep -qE "^${name%.html} " <<< "$pages" || corpus_fail "$path is not pinned in scripts/vendor/belastingdienst.sh"
  done
  want="$(corpus_pin_sha256 "$(corpus_pin_cell "$pages_item")")"
  got="$(corpus_tree_digest "$dest/pages")"
  [[ "$got" = "$want" ]] || corpus_fail "$dest/pages hashes to $got, $corpus_matrix pins $want"

  listed="$(odb_pins)"
  while read -r base url want; do
    [[ -n "$base" ]] || continue
    corpus_check_pin "$dest/PROVENANCE.md" "Package $base" "$want"
    if [[ ! -d "$dest/odb/$base" ]]; then
      corpus_fail "$dest/odb/$base is missing"
      continue
    fi
    corpus_check_tree "$dest/odb/$base" "$dest/PROVENANCE.md" "Members digest $base"
    if [[ -f "$cache/$base.zip" ]]; then
      got="$(corpus_sha256 "$cache/$base.zip")"
      [[ "$got" = "$want" ]] || corpus_fail "$cache/$base.zip hashes to $got, $corpus_matrix pins $want"
    fi
  done <<< "$listed"
  for path in "$dest"/odb/*; do
    [[ -e "$path" ]] || continue
    grep -qE "^${path##*/} " <<< "$listed" || corpus_fail "$path is not pinned in $corpus_matrix"
  done
  while IFS= read -r path; do
    corpus_fail "$path is in the tree; PDFs and nested ZIPs of the ODB packages are cache only"
  done < <(find "$dest" -type f \( -iname '*.pdf' -o -iname '*.zip' \))
  for path in "$dest"/*; do
    case "${path##*/}" in
      PROVENANCE.md | pages | odb) ;;
      *) corpus_fail "$path is not part of the corpus" ;;
    esac
  done
}

fetch() {
  local name want url got base members m digest
  mkdir -p "$tmp/pages" "$cache"
  : > "$tmp/pages.md"
  while read -r name want url; do
    say "$url"
    corpus_download "$url" "$tmp/pages/$name.html" || die "download of $url failed"
    got="$(corpus_sha256 "$tmp/pages/$name.html")"
    [[ "$got" = "$want" ]] ||
      die "$name.html hashes to $got, the script pins $want; the page changed, read it against docs/rules-as-code.md and re-pin"
    if grep -qiE '<img[^>]+src="data:' "$tmp/pages/$name.html"; then
      die "$name.html embeds an image, which the CC0 grant excepts"
    fi
    # shellcheck disable=SC2016 # the backticks are Markdown, not a command
    printf -- '- `pages/%s.html` sha256 `%s`\n  <%s>\n' "$name" "$got" "$url" >> "$tmp/pages.md"
  done <<< "$(page_list)"
  digest="$(corpus_tree_digest "$tmp/pages")"
  want="$(corpus_pin_sha256 "$(corpus_pin_cell "$pages_item")")"
  [[ "$digest" = "$want" ]] || die "the pages hash to $digest, the '$pages_item' row pins $want; move the row with the page pins"

  : > "$tmp/odb.md"
  while read -r base url want; do
    [[ -n "$base" ]] || continue
    say "$url"
    corpus_download "$url" "$tmp/$base.zip" || die "download of $url failed"
    got="$(corpus_sha256 "$tmp/$base.zip")"
    [[ "$got" = "$want" ]] || die "$base.zip hashes to $got, the pin records $want; ODB replaced it, read the new version and re-pin"
    cp "$tmp/$base.zip" "$cache/$base.zip"
    members="$(unzip -Z1 "$tmp/$base.zip" | grep -vE '/$' | grep -iE "$member_pattern" | grep -vE "$filing_only" || true)"
    [[ -n "$members" ]] || die "$base.zip has no machine-readable members"
    mkdir -p "$tmp/odb/$base"
    while IFS= read -r m; do
      mkdir -p "$tmp/odb/$base/$(dirname "$m")"
      unzip -p "$tmp/$base.zip" "$m" > "$tmp/odb/$base/$m"
    done <<< "$members"
    digest="$(corpus_tree_digest "$tmp/odb/$base")"
    # shellcheck disable=SC2016 # the backticks are Markdown, not a command
    {
      printf -- '- Package %s: `%s` sha256 `%s` (%s bytes; cached as `%s/%s.zip`)\n' \
        "$base" "$url" "$got" "$(wc -c < "$tmp/$base.zip" | tr -d '[:space:]')" "$cache" "$base"
      printf -- '- Members digest %s: `%s` (%s of its %s files committed;\n  the PDFs, nested ZIPs and filing-only members stay cache only)\n' \
        "$base" "$digest" "$(corpus_file_count "$tmp/odb/$base")" \
        "$(unzip -Z1 "$tmp/$base.zip" | grep -cvE '/$')"
    } >> "$tmp/odb.md"
  done <<< "$(odb_pins)"

  rm -rf "$dest"
  mkdir -p "$dest"
  cp -R "$tmp/pages" "$dest/pages"
  if [[ -d "$tmp/odb" ]]; then cp -R "$tmp/odb" "$dest/odb"; fi

  {
    cat << PROV
<!-- This file describes vendored third-party material; the bytes beside it
     keep their upstream terms, not the licence of this repository. -->

# Provenance: Belastingdienst guidance and ODB specifications

Vendored verbatim by \`scripts/vendor/belastingdienst.sh\`. Never edit a file
here: change the pin and re-run the script.

- Source: <https://www.belastingdienst.nl/> (guidance pages) and
  <https://odb.belastingdienst.nl/> (Ondersteuning Digitaal Berichtenverkeer,
  the documentation for software that files through Digipoort)
- Fetched: $fetched
- Pages: $(corpus_file_count "$dest/pages"), each pinned by URL and sha256 in
  the script; their tree digest is the "$pages_item" row
- Licence: CC0 1.0 for text. The Belastingdienst copyright page
  (vendored as \`pages/copyright.html\`), read on 2026-12-14: "Op de tekst
  van belastingdienst.nl is de Creative Commons Zero verklaring (CC0 Public
  Domain) van toepassing. Dit betekent dat u de inhoud mag kopiëren,
  aanpassen en verspreiden, zowel voor commerciële als niet-commerciële
  doeleinden. Tenzij bij een bepaald onderdeel anders staat vermeld." and
  "De CC0-verklaring geldt niet voor foto's, video's, infographics en alle
  andere vormen van beeld op deze website." Reuse must never suggest the
  Belastingdienst reviewed or approved our version. The ODB copyright page
  (vendored as \`pages/odb-copyright.html\`): "Op de tekst van deze website
  is de Creative Commons Zero verklaring (CC0 Public Domain) van
  toepassing. Dit betekent dat wij elke vorm van hergebruik van de tekst
  toestaan, tenzij bij een bepaald onderdeel anders staat vermeld." No
  vendored member states other terms. The HTML pages only reference images
  (the logo, screenshots) and none is vendored; the ODB PDFs embed images,
  so the PDFs and the nested ZIPs stay in \`$cache/\` and are never
  committed.
- Status: guidance, not law. Where a page and the law in
  \`docs/specs/wetten-overheid/\` differ, the law governs and the difference
  is an issue to raise.

## Pages

PROV
    cat "$tmp/pages.md"
    cat << PROV

## ODB packages

PROV
    cat "$tmp/odb.md"
    cat << PROV

## Refresh

1. Pages: re-run the script; a changed page fails with its name. Read the
   change against \`docs/rules-as-code.md\`, update its sha256 in the script
   and the tree digest of the "$pages_item" row.
2. ODB: read <https://odb.belastingdienst.nl/documentatie/> for a new
   version (vNN) of a pinned stream or the next tax year's stream, and add
   or move its \`$odb_prefix...\` row to the ZIP URL and sha256.
3. Run \`scripts/vendor/belastingdienst.sh\` and \`scripts/checks/versions.sh\`.
PROV
  } > "$dest/PROVENANCE.md"
  say "$(corpus_file_count "$dest/pages") pages and $(find "$dest/odb" -type f 2> /dev/null | wc -l | tr -d '[:space:]') ODB members vendored"
}

case "${1:-}" in
  --check)
    corpus_require shasum awk
    check
    corpus_check_done "$dest at its pinned pages and ODB packages"
    exit 0
    ;;
  "") ;;
  *) die "usage: scripts/vendor/belastingdienst.sh [--check]" ;;
esac

corpus_require curl shasum awk unzip

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
fetched="$(corpus_fetched)"

fetch
