#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
#
# Shared helpers for the Claude Code hooks in this directory. Each hook reads
# the tool-call JSON once and asks this file for the fields it needs. jq is
# preferred; without it a sed fallback reads the one string field asked for.

# Reads the tool-call JSON on stdin into $payload.
read_payload() {
  payload="$(cat)"
}

# Prints the string at the jq path $1 of the tool-call JSON, or nothing.
field() {
  if command -v jq >/dev/null 2>&1; then
    printf '%s' "$payload" | jq -r "$1 // empty" 2>/dev/null || true
  else
    local key="${1##*.}"
    printf '%s' "$payload" | sed -n "s/.*\"$key\"[[:space:]]*:[[:space:]]*\"\\([^\"]*\\)\".*/\\1/p" | head -n 1
  fi
}

# Prints the root of the git checkout holding path $1 (a worktree under
# .claude/worktrees/ counts as its own checkout), else the project root.
checkout_root() {
  local dir
  dir="$(dirname -- "$1")"
  git -C "$dir" rev-parse --show-toplevel 2>/dev/null || printf '%s' "${CLAUDE_PROJECT_DIR:-.}"
}

# Prints each simple command of the shell text $1 on its own line, its words
# unquoted and joined by \x1f. Text a command only reads as data (a quoted
# argument, a heredoc body) stays inside one word, so a guard that judges the
# words passes a command that only mentions another. Text that runs is split
# in turn: the script of `sh -c` and `eval`, a heredoc or here-string a shell
# reads, a command substitution, and the string literals of an interpreter
# script (`python3 -c`, `node -e`). A heredoc read by any other command is
# printed once more as the reader's words with the body as one last word.
# The target of an output redirection (> file) is printed on a line of its
# own, so a guard still sees the file written but no check reads it as an
# argument of the command.
simple_commands() {
  local LC_ALL=C s="$1" i=0 n=${#1} c quote="" dq="" word="" inword=0 rest line delim here="" kind="" h entry q body target=0
  local -a words=() heredocs=() readers=() targets=()
  flush_word() {
    if ((inword && target)); then
      targets+=("${word//$'\n'/ }")
      target=0
    elif ((inword)); then
      words+=("${word//$'\n'/ }")
      case "$here" in
      shell) simple_commands "$word" ;;
      script) script_literals "$word" ;;
      esac
      here=""
    fi
    word="" inword=0
  }
  # Sets kind to how the command being read runs its standard input.
  reader_kind() {
    local x
    kind=data
    for x in ${words[@]+"${words[@]}"}; do
      [[ "$x" == *[[:space:]]* ]] && continue
      case "${x##*/}" in
      sh | bash | zsh | dash | ksh) kind=shell && return 0 ;;
      python* | node | perl | ruby | php) kind=script && return 0 ;;
      esac
    done
  }
  # Splits the argument after the first word from $1 that matches the regex $2.
  script_after() {
    local j
    for ((j = $1 + 1; j < ${#words[@]} - 1; j++)); do
      if [[ "${words[j]}" =~ $2 ]]; then
        if [[ "$3" == shell ]]; then simple_commands "${words[j + 1]}"; else script_literals "${words[j + 1]}"; fi
        return 0
      fi
    done
  }
  emit() {
    flush_word
    target=0
    if ((${#targets[@]})); then printf '%s\n' "${targets[@]}"; fi
    targets=()
    ((${#words[@]})) || return 0
    local IFS=$'\x1f' j x
    printf '%s\n' "${words[*]}"
    for ((j = 0; j < ${#words[@]}; j++)); do
      x="${words[j]}"
      [[ "$x" == *[[:space:]]* ]] && continue
      case "${x##*/}" in
      eval)
        IFS=' '
        simple_commands "${words[*]:j+1}"
        break
        ;;
      sh | bash | zsh | dash | ksh)
        script_after "$j" '^-[a-z]*c[a-z]*$' shell
        break
        ;;
      python* | node | perl | ruby | php)
        script_after "$j" '^-(c|e|E|r|p|-eval|-print)$' script
        break
        ;;
      esac
    done
    words=()
  }
  while ((i < n)); do
    c="${s:i:1}"
    i=$((i + 1))
    if [[ "$quote" == "'" ]]; then
      if [[ "$c" == "'" ]]; then quote=""; else word+="$c"; fi
      continue
    fi
    if [[ "$quote" == '"' ]]; then
      if [[ "$c" == '"' ]]; then
        quote=""
        subst_scan "$dq"
        dq=""
      elif [[ "$c" == "\\" && $i -lt $n ]]; then
        word+="${s:i:1}"
        dq+="$c${s:i:1}"
        i=$((i + 1))
      else
        word+="$c"
        dq+="$c"
      fi
      continue
    fi
    case "$c" in
    "'" | '"')
      quote="$c"
      inword=1
      ;;
    "\\")
      if [[ "${s:i:1}" != $'\n' ]]; then word+="${s:i:1}" inword=1; fi
      i=$((i + 1))
      ;;
    ' ' | $'\t') flush_word ;;
    '#')
      if ((inword)); then
        word+="$c"
      else
        rest="${s:i}"
        line="${rest%%$'\n'*}"
        i=$((i + ${#line}))
      fi
      ;;
    '<')
      flush_word
      if [[ "${s:i:2}" == '<<' ]]; then
        i=$((i + 2))
        reader_kind
        here="$kind"
      elif [[ "${s:i:1}" == '<' ]]; then
        i=$((i + 1))
        [[ "${s:i:1}" == - ]] && i=$((i + 1))
        while [[ "${s:i:1}" == ' ' || "${s:i:1}" == $'\t' ]]; do i=$((i + 1)); done
        rest="${s:i}"
        delim="${rest%%[[:space:];&|<>()]*}"
        i=$((i + ${#delim}))
        q=0
        [[ "$delim" == *[\"\'\\]* ]] && q=1
        delim="${delim//[\"\'\\]/}"
        reader_kind
        heredocs+=("$kind:$q:$delim")
        printf -v line '%s\x1f' ${words[@]+"${words[@]}"}
        readers+=("$line")
      fi
      ;;
    $'\n' | ';' | '&' | '|' | '(' | ')' | '`')
      emit
      if [[ "$c" == $'\n' ]]; then
        for ((h = 0; h < ${#heredocs[@]}; h++)); do
          entry="${heredocs[h]}"
          kind="${entry%%:*}"
          entry="${entry#*:}"
          q="${entry%%:*}"
          delim="${entry#*:}"
          body=""
          while ((i < n)); do
            rest="${s:i}"
            line="${rest%%$'\n'*}"
            i=$((i + ${#line} + 1))
            [[ "${line#"${line%%[!$'\t']*}"}" == "$delim" ]] && break
            body+="$line"$'\n'
          done
          if [[ "$kind" == shell ]]; then
            simple_commands "$body"
            continue
          fi
          [[ "$kind" == script ]] && script_literals "$body"
          printf '%s%s\n' "${readers[h]}" "${body//$'\n'/ }"
          ((q)) || subst_scan "$body"
        done
        heredocs=() readers=()
      fi
      ;;
    '>')
      # The file descriptors of a redirection (2>&1) are no words; its target
      # file is one, printed apart from the command's words.
      if [[ "$word" =~ ^[0-9]+$ ]]; then word="" inword=0; else flush_word; fi
      while [[ "${s:i:1}" == [\>\|] ]]; do i=$((i + 1)); done
      if [[ "${s:i:1}" == '&' ]]; then
        i=$((i + 1))
        while [[ "${s:i:1}" == [0-9-] ]]; do i=$((i + 1)); done
      else
        target=1
      fi
      ;;
    *)
      word+="$c"
      inword=1
      ;;
    esac
  done
  emit
}

# Splits each command substitution, $(...) or `...`, of the text $1 (a
# double-quoted string or an unquoted heredoc body), which the shell runs.
subst_scan() {
  local t="$1" p=0 m=${#1} ch start depth
  [[ "$t" == *"\$("* || "$t" == *"\`"* ]] || return 0
  while ((p < m)); do
    ch="${t:p:1}"
    p=$((p + 1))
    case "$ch" in
    "\\") p=$((p + 1)) ;;
    '`')
      start=$p
      while ((p < m)) && [[ "${t:p:1}" != '`' ]]; do
        [[ "${t:p:1}" == "\\" ]] && p=$((p + 1))
        p=$((p + 1))
      done
      simple_commands "${t:start:p-start}"
      p=$((p + 1))
      ;;
    '$')
      [[ "${t:p:1}" == '(' ]] || continue
      p=$((p + 1))
      start=$p
      depth=1
      while ((p < m && depth)); do
        case "${t:p:1}" in
        '(') depth=$((depth + 1)) ;;
        ')') depth=$((depth - 1)) ;;
        esac
        p=$((p + 1))
      done
      simple_commands "${t:start:p-start-1+depth}"
      ;;
    esac
  done
}

# Splits each string literal of the interpreter script $1 as shell text, so a
# command it hands to os.system or exec counts as one that runs.
script_literals() {
  local t="$1" p=0 m=${#1} ch start
  while ((p < m)); do
    ch="${t:p:1}"
    p=$((p + 1))
    case "$ch" in
    "'" | '"' | '`')
      start=$p
      while ((p < m)) && [[ "${t:p:1}" != "$ch" ]]; do
        [[ "${t:p:1}" == "\\" ]] && p=$((p + 1))
        p=$((p + 1))
      done
      simple_commands "${t:start:p-start}"
      p=$((p + 1))
      ;;
    esac
  done
}

# Prints the subcommand of the first git in the simple command $1 (words
# joined by \x1f, as simple_commands prints them), or nothing.
git_subcommand() {
  local -a w=()
  local j
  IFS=$'\x1f' read -r -a w <<<"$1"
  for ((j = 0; j < ${#w[@]}; j++)); do
    [[ "${w[j]##*/}" == git && "${w[j]}" != *[[:space:]]* ]] && break
  done
  for ((j = j + 1; j < ${#w[@]}; j++)); do
    case "${w[j]}" in
    -C | -c | --git-dir | --work-tree | --namespace | --exec-path | --config-env) j=$((j + 1)) ;;
    -*) ;;
    *)
      printf '%s' "${w[j]}"
      return 0
      ;;
    esac
  done
}
