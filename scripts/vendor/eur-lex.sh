#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# shellcheck disable=SC2154 # the corpus_* variables are set by scripts/vendor/lib/corpus.sh
# scripts/vendor/eur-lex.sh
#
# Vendors the EU legal acts OpenCash implements into docs/specs/eur-lex/: for
# every `EU CELEX ...` row of the "Dutch fiscal and legal corpora" table of
# docs/VERSIONS.md, the Dutch-language Official Journal publication of that
# act as the Publications Office's Cellar serves it, at the immutable
# manifestation URL the row pins
#
#   https://publications.europa.eu/resource/cellar/<work-uuid>.<expression>.<manifestation>/DOC_1
#
# verified against the row's sha256. The run also asks Cellar which
# manifestation the CELEX number resolves to for Dutch XHTML today and warns
# when that is no longer the pinned one (a re-publication to read).
#
# eur-lex.europa.eu itself answers automated clients with a bot challenge, so
# the bytes come from Cellar, the repository EUR-Lex is built on. Commission
# Decision 2011/833/EU on the reuse of Commission documents is vendored with
# the acts as the reuse terms; see PROVENANCE.md.
#
# Usage:
#   scripts/vendor/eur-lex.sh          fetch every pinned act and stamp
#   scripts/vendor/eur-lex.sh --check  fetch nothing; hash the vendored acts
#                                      against the rows
#
# Requires: curl, shasum, awk.
#
# No specification governs this file: our own design (the vendoring rule of
# .claude/rules/vendored-inputs.md).

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$root"

# shellcheck source=scripts/vendor/lib/corpus.sh
# shellcheck disable=SC1091 # shellcheck is not run with -x; the library is checked on its own
. "$root/scripts/vendor/lib/corpus.sh"

dest="docs/specs/eur-lex"
prefix="EU CELEX "
cellar="https://publications.europa.eu/resource"

# One line per pinned act: `celex url sha256 file`.
pins() {
  local item pin celex url sha
  while IFS= read -r item; do
    celex="${item#"$prefix"}"
    # An act (32016R0679) or one of its corrigenda (32016R0679R(02)).
    grep -qE '^3[0-9]{4}[A-Z][0-9]{4}(R\([0-9]{2}\))?$' <<< "$celex" || die "the '$item' row names no CELEX number"
    pin="$(corpus_pin_cell "$item")"
    url="$(awk '{ print $1; exit }' <<< "$pin")"
    grep -qE "^$cellar/cellar/[0-9a-f-]{36}\\.[0-9]{4}\\.[0-9]{2}/DOC_1\$" <<< "$url" ||
      die "the '$item' row names no Cellar manifestation URL: '$url'"
    sha="$(corpus_pin_sha256 "$pin")"
    printf '%s %s %s %s\n' "$celex" "$url" "$sha" "${celex//[()]/}.nl.xhtml"
  done < <(corpus_pin_items "$prefix")
}

check() {
  local celex url want file got path listed
  corpus_check_provenance "$dest"
  listed="$(pins)"
  [[ -n "$listed" ]] || die "$corpus_matrix has no '$prefix...' rows"
  while read -r celex url want file; do
    if [[ -f "$dest/$file" ]]; then
      got="$(corpus_sha256 "$dest/$file")"
      [[ "$got" = "$want" ]] || corpus_fail "$dest/$file hashes to $got, $corpus_matrix pins $want"
    else
      corpus_fail "$dest/$file is missing"
    fi
    grep -qF "\`$file\` sha256 \`$want\`" "$dest/PROVENANCE.md" ||
      corpus_fail "$dest/PROVENANCE.md does not record $file at $want"
  done <<< "$listed"
  for path in "$dest"/*; do
    file="${path##*/}"
    [[ "$file" = "PROVENANCE.md" ]] && continue
    grep -qE " $file\$" <<< "$listed" || corpus_fail "$path is not pinned in $corpus_matrix"
  done
  corpus_check_tree "$dest" "$dest/PROVENANCE.md" "Tree digest"
}

fetch() {
  local celex url want file got now title oj encoded
  : > "$tmp/files.md"
  while read -r celex url want file; do
    say "$celex $url"
    corpus_curl -H 'Accept: application/xhtml+xml' "$url" -o "$tmp/$file" || die "download of $url failed"
    got="$(corpus_sha256 "$tmp/$file")"
    [[ "$got" = "$want" ]] || die "$file hashes to $got, the pin records $want; Cellar changed this manifestation, read it and re-pin"
    grep -qF 'Publicatieblad van de Europese Unie' "$tmp/$file" || die "$file is not a Dutch Official Journal publication"
    # The manifestation the CELEX number resolves to for Dutch XHTML today.
    encoded="${celex//(/%28}"
    now="$(curl --proto '=https' --tlsv1.2 -sS -A "$corpus_ua" -o /dev/null -w '%{redirect_url}' \
      -H 'Accept: application/xhtml+xml' -H 'Accept-Language: nld' "$cellar/celex/${encoded//)/%29}")"
    now="${now/#http:/https:}"
    [[ "$now" = "$url" ]] || say "warning: CELEX $celex now resolves to $now, not the pinned $url; read it and decide"
    # The OJ reference has two forms: L_<series+number>NL.<page>.xml, and
    # L_<year+act>NL.<page>.fmx.xml for the act-by-act OJ since 2023.
    title="$(grep -oE '<p class="(oj-)?doc-ti"[^>]*>[^<]+' "$tmp/$file" | head -n1 | sed 's/.*>//' || true)"
    oj="$(grep -oE 'L_[0-9]{7,9}NL\.[0-9]{6,8}(\.fmx)?\.xml' "$tmp/$file" | head -n1 || true)"
    # shellcheck disable=SC2016 # the backticks are Markdown, not a command
    printf -- '- CELEX %s, %s (%s): `%s` sha256 `%s` (%s bytes)\n  <%s>\n' \
      "$celex" "${title:-title not read}" "${oj:-OJ reference not read}" "$file" "$got" \
      "$(wc -c < "$tmp/$file" | tr -d '[:space:]')" "$url" >> "$tmp/files.md"
  done <<< "$(pins)"

  rm -rf "$dest"
  mkdir -p "$dest"
  while read -r celex url want file; do
    cp "$tmp/$file" "$dest/$file"
  done <<< "$(pins)"
  digest="$(corpus_tree_digest "$dest")"

  {
    cat << PROV
<!-- This file describes vendored third-party material; the bytes beside it
     keep their upstream terms, not the licence of this repository. -->

# Provenance: EU legal acts (Official Journal, Dutch)

Vendored verbatim by \`scripts/vendor/eur-lex.sh\`. Never edit a file here:
change its \`EU CELEX ...\` row in docs/VERSIONS.md and re-run the script.

- Source: the Cellar repository of the Publications Office of the EU
  (<$cellar/>), which EUR-Lex (<https://eur-lex.europa.eu/>) publishes
  from; each file is the Dutch XHTML manifestation of the act as first
  published in the Official Journal (not a consolidated version)
- Pinned by: Cellar manifestation URL + sha256, one row per act
- Fetched: $fetched
- Files: $(corpus_file_count "$dest")
- Tree digest: \`$digest\`
- Licence: reuse is authorised. Commission Decision 2011/833/EU (CELEX
  32011D0833, vendored here), art. 6 lid 1, read on 2026-12-14: "Documenten
  voor hergebruik worden ter beschikking gesteld zonder dat hiervoor een
  verzoek moet worden ingediend, tenzij anders is bepaald en zonder
  beperkingen of, indien van toepassing met een open vergunning", with the
  conditions of art. 6 lid 2: "de verplichting voor de hergebruiker om de
  bron van de documenten te vermelden" and "de verplichting de
  oorspronkelijke betekenis of boodschap van de documenten niet te
  wijzigen". The Commission's legal notice
  (<https://commission.europa.eu/legal-notice_en>, read on 2026-12-14):
  "Unless otherwise indicated (e.g. in individual copyright notices),
  content owned by the EU on this website is licensed under the Creative
  Commons Attribution 4.0 International (CC BY 4.0) licence". Source:
  © European Union, <https://eur-lex.europa.eu/>; the copies are
  unmodified. OPEN POINT: the EUR-Lex legal notice itself
  (<https://eur-lex.europa.eu/content/legal-notice/legal-notice.html>)
  could not be read by an automated client on 2026-12-14 (bot challenge);
  the owner should read it in a browser and confirm, and the acts revert to
  cache only if it says otherwise. Only the Official Journal is authentic;
  a corrigendum is its own file (CELEX \`...R(NN)\`) beside its act, and
  later amendments are not in these files.

## Files

PROV
    cat "$tmp/files.md"
    cat << PROV

## Refresh

1. Look up the act on EUR-Lex for corrigenda, amendments or a consolidated
   version the rules need, and resolve the Dutch XHTML manifestation with
   \`curl -sI -H 'Accept: application/xhtml+xml' -H 'Accept-Language: nld'
   $cellar/celex/<CELEX>\`.
2. Move the \`EU CELEX ...\` row to that URL and its sha256.
3. Run \`scripts/vendor/eur-lex.sh\` and \`scripts/checks/versions.sh\`.
PROV
  } > "$dest/PROVENANCE.md"
  say "$(corpus_file_count "$dest") acts vendored, tree digest $digest"
}

case "${1:-}" in
  --check)
    corpus_require shasum awk
    check
    corpus_check_done "$dest at the manifestations $corpus_matrix pins"
    exit 0
    ;;
  "") ;;
  *) die "usage: scripts/vendor/eur-lex.sh [--check]" ;;
esac

corpus_require curl shasum awk sed

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
fetched="$(corpus_fetched)"

fetch
