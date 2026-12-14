# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: AGPL-3.0-only
# shellcheck shell=bash
# shellcheck disable=SC2154 # the corpus_* variables are set by scripts/vendor/lib/corpus.sh
# Helpers for the cache-only sources under scripts/vendor/, sourced after
# scripts/vendor/lib/corpus.sh (whose interface this file only uses).
#
# A source whose licence forbids redistribution, or states none, is fetched
# into the git-ignored .vendor-cache/<name>/ and never committed; only
# docs/specs/<name>/PROVENANCE.md is (.claude/rules/vendored-inputs.md, mode
# `cache`). Its row of docs/VERSIONS.md pins the sha256 over the whole cache
# tree (corpus_tree_digest), so one pin covers every file of the source; the
# PROVENANCE.md lists the sha256 of each file beside its URL.
#
# A script declares its files with cache_entry, then calls cache_fetch (the
# fetch) or cache_check (the offline --check). The provenance text itself is
# the script's own; cache_file_list prints the per-file list it embeds.
#
# No specification governs this file: our own design.

cache_root=".vendor-cache"
cache_paths=()
cache_urls=()

# cache_entry PATH URL: the file PATH of the cache tree is the bytes URL
# answers, verbatim. URL must be immutable or checked by the tree pin.
cache_entry() {
  cache_paths+=("$1")
  cache_urls+=("$2")
}

cache_reset() {
  cache_paths=()
  cache_urls=()
}

# cache_fetch NAME PIN: downloads every declared entry into a scratch tree,
# refuses it unless the tree hashes to PIN, then replaces
# .vendor-cache/NAME with it. Prints nothing on success; the caller writes
# the provenance.
cache_fetch() {
  local name="$1" pin="$2" scratch i path got
  scratch="$(mktemp -d)"
  for i in "${!cache_paths[@]}"; do
    path="${cache_paths[$i]}"
    mkdir -p "$scratch/$(dirname "$path")"
    say "${cache_urls[$i]}"
    corpus_download "${cache_urls[$i]}" "$scratch/$path" || {
      rm -rf "$scratch"
      die "download of ${cache_urls[$i]} failed"
    }
  done
  got="$(corpus_tree_digest "$scratch")"
  if [[ "$got" != "$pin" ]]; then
    for i in "${!cache_paths[@]}"; do
      printf '%s: %s  %s\n' "$corpus_script" "$(corpus_sha256 "$scratch/${cache_paths[$i]}")" "${cache_paths[$i]}" >&2
    done
    rm -rf "$scratch"
    die "$name hashes to $got, $corpus_matrix pins $pin: upstream changed; read the change and re-pin deliberately"
  fi
  rm -rf "${cache_root:?}/$name"
  mkdir -p "$cache_root"
  mv "$scratch" "$cache_root/$name"
}

# The per-file list a PROVENANCE.md embeds: one bullet per entry.
cache_file_list() {
  local name="$1" i path tick='`'
  for i in "${!cache_paths[@]}"; do
    path="${cache_paths[$i]}"
    printf -- '- %s%s%s sha256 %s%s%s, from <%s>\n' "$tick" "$path" "$tick" \
      "$tick" "$(corpus_sha256 "$cache_root/$name/$path")" "$tick" "${cache_urls[$i]}"
  done
}

# cache_check NAME PIN: the offline --check of a cache-only source. The
# committed tree holds only PROVENANCE.md, which records mode `cache` and the
# pin; when the cache is present (it is git-ignored, so never in CI) its
# bytes still hash to the pin.
cache_check() {
  local name="$1" pin="$2" dest="docs/specs/$1" stray
  corpus_check_provenance "$dest"
  stray="$(find "$dest" -mindepth 1 ! -name PROVENANCE.md | head -n1)"
  [[ -z "$stray" ]] || corpus_fail "$stray is committed, but $name is cache only: no copy may enter the tree"
  corpus_check_pin "$dest/PROVENANCE.md" Mode "cache"
  local recorded
  recorded="$(corpus_provenance_digest "$dest/PROVENANCE.md" "Cache tree digest")"
  [[ "$recorded" = "$pin" ]] ||
    corpus_fail "$dest/PROVENANCE.md records cache tree digest '${recorded:-nothing}', $corpus_matrix pins $pin"
  if [[ -d "$cache_root/$name" ]]; then
    local got
    got="$(corpus_tree_digest "$cache_root/$name")"
    [[ "$got" = "$pin" ]] ||
      corpus_fail "$cache_root/$name hashes to $got, $corpus_matrix pins $pin; re-run the script"
  else
    say "note: $cache_root/$name is absent (git-ignored); checked the provenance only"
  fi
}
